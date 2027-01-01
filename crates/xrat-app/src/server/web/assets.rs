use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

use axum::{
    body::{Body, Bytes},
    extract::Request,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};

#[derive(rust_embed::RustEmbed)]
#[folder = "web-assets/"]
struct Assets;

const ASSET_CACHE_CONTROL: &str = "public, max-age=0, must-revalidate";

struct PreparedAsset {
    bytes: Bytes,
    etag: String,
    gzip: Option<Bytes>,
}

static PREPARED_ASSETS: OnceLock<Mutex<HashMap<String, Arc<PreparedAsset>>>> = OnceLock::new();

pub async fn serve(request: Request) -> Response {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let path = request.uri().path().trim_start_matches('/');
    if path.starts_with("api/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let file = if path.is_empty() || !path.contains('.') {
        "index.html"
    } else {
        path
    };
    let Some(asset) = Assets::get(file) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Web UI assets unavailable; build with just web-build before compiling XRAT",
        )
            .into_response();
    };
    let prepared = prepared_asset(file, &asset.data);
    let headers = request.headers();
    let etag = HeaderValue::from_str(&prepared.etag).ok();
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| matches_etag(value, &prepared.etag))
    {
        let mut response = Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header(header::CACHE_CONTROL, ASSET_CACHE_CONTROL)
            .header(header::VARY, "Accept-Encoding")
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
        if let Some(etag) = etag {
            response.headers_mut().insert(header::ETAG, etag);
        }
        return response;
    }

    let use_gzip = prepared.gzip.is_some() && accepts_gzip(headers);
    let body_bytes: Body = if request.method() == Method::HEAD {
        Body::empty()
    } else if use_gzip {
        Body::from(prepared.gzip.as_ref().expect("gzip body exists").clone())
    } else {
        Body::from(prepared.bytes.clone())
    };
    let content_length = if use_gzip {
        prepared.gzip.as_ref().map(Bytes::len).unwrap_or(0)
    } else {
        prepared.bytes.len()
    };

    let content_type = mime_guess::from_path(file)
        .first_or_octet_stream()
        .to_string();
    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, ASSET_CACHE_CONTROL)
        .header(header::VARY, "Accept-Encoding")
        .header(header::CONTENT_LENGTH, content_length)
        .body(body_bytes)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    if let Some(etag) = etag {
        response.headers_mut().insert(header::ETAG, etag);
    }
    if use_gzip {
        response
            .headers_mut()
            .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    response
}

fn prepared_asset(file: &str, data: &[u8]) -> Arc<PreparedAsset> {
    let cache = PREPARED_ASSETS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(asset) = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(file)
    {
        return Arc::clone(asset);
    }
    let digest = Sha256::digest(data);
    let etag = format!(
        "\"{}\"",
        digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    let gzip = compressible(file).then(|| Bytes::from(gzip(data)));
    let prepared = Arc::new(PreparedAsset {
        bytes: Bytes::copy_from_slice(data),
        etag,
        gzip,
    });
    cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(file.to_string(), Arc::clone(&prepared));
    prepared
}

fn compressible(file: &str) -> bool {
    let extension = file
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    matches!(
        extension.as_deref(),
        Some("html" | "js" | "wasm" | "css" | "json" | "svg" | "txt" | "webmanifest" | "d.ts")
    )
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    if encoder.write_all(data).is_err() {
        return Vec::new();
    }
    encoder.finish().unwrap_or_default()
}

fn accepts_gzip(headers: &HeaderMap) -> bool {
    let Some(value) = headers
        .get(header::ACCEPT_ENCODING)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    value.split(',').any(|part| {
        let mut pieces = part.split(';');
        let encoding = pieces.next().unwrap_or_default().trim();
        if !encoding.eq_ignore_ascii_case("gzip") && encoding != "*" {
            return false;
        }
        !pieces.any(|parameter| {
            parameter
                .trim()
                .strip_prefix("q=")
                .and_then(|quality| quality.parse::<f32>().ok())
                .is_some_and(|quality| quality <= 0.0)
        })
    })
}

fn matches_etag(header: &str, etag: &str) -> bool {
    header.split(',').any(|candidate| {
        let candidate = candidate.trim();
        candidate == "*" || candidate == etag
    })
}

#[cfg(test)]
mod tests {
    use super::{accepts_gzip, compressible, matches_etag};
    use axum::http::{HeaderMap, HeaderValue, header};

    #[test]
    fn gzip_negotiation_and_etags_handle_common_headers() {
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
        assert!(accepts_gzip(&headers));
        headers.insert(
            header::ACCEPT_ENCODING,
            HeaderValue::from_static("br, gzip;q=0.8"),
        );
        assert!(accepts_gzip(&headers));
        headers.insert(
            header::ACCEPT_ENCODING,
            HeaderValue::from_static("gzip;q=0"),
        );
        assert!(!accepts_gzip(&headers));
        assert!(matches_etag("\"abc\", \"def\"", "\"def\""));
        assert!(matches_etag("*", "\"def\""));
        assert!(!matches_etag("\"abc\"", "\"def\""));
        assert!(compressible("xrat_web_bg.wasm"));
        assert!(compressible("index.html"));
        assert!(!compressible("icon.png"));
    }
}
