use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use xrat_config::napsternet::NapsternetDecoded;
use xrat_support::url::looks_like_url;
use xrat_web::types::{NapsternetRequest, NapsternetResult};

use crate::app::{AppError, Result, import};

pub(crate) async fn decode(request: &NapsternetRequest) -> Result<NapsternetDecoded> {
    let password = request
        .password
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let filename = request
        .filename
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let input = request.input.trim();

    let (bytes, decode_filename) = if let Some(encoded) = request
        .content_base64
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        let bytes = STANDARD
            .decode(encoded.split_whitespace().collect::<String>().as_bytes())
            .map_err(|_| AppError::InvalidArgument("uploaded file is not valid base64".into()))?;
        (bytes, filename)
    } else if input.is_empty() {
        return Err(AppError::InvalidArgument(
            "provide an NPVT/NPVS file, link, or encoded content".into(),
        ));
    } else if looks_like_url(input) {
        let (source, bytes) = import::load_subscription_input(input, &Default::default()).await?;
        let decode_filename = filename.or_else(|| super::catalog_import::source_filename(&source));
        (bytes, decode_filename)
    } else {
        (input.as_bytes().to_vec(), filename)
    };

    import::decode_napsternet(&bytes, decode_filename.as_deref(), password)
}

pub(crate) fn response(decoded: NapsternetDecoded) -> NapsternetResult {
    NapsternetResult {
        format: decoded.format.as_str().to_string(),
        links: decoded.links,
        raw_blocks: decoded.raw_blocks,
        creator_message: decoded.creator_message,
    }
}
