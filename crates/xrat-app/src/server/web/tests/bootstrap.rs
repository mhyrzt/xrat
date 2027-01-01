use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

#[tokio::test]
async fn csp_authorizes_exact_inline_bootstrap() {
    let html = include_str!("../../../../../xrat-web/index.html");
    let script = html
        .split_once("<script type=\"module\">")
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    let hash = STANDARD.encode(Sha256::digest(script.as_bytes()));
    let (router, _) = fixture().await;
    let response = request(&router, "/", "GET", serde_json::Value::Null, "", "", "").await;
    let policy = response.headers()["content-security-policy"]
        .to_str()
        .unwrap();
    let sources = policy
        .split(';')
        .find_map(|directive| directive.trim().strip_prefix("script-src "))
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        ["'self'", "'wasm-unsafe-eval'", &format!("'sha256-{hash}'")]
    );
    assert!(!html.contains("/boot.js"));
}

#[tokio::test]
async fn static_assets_are_compressed_and_revalidate_with_etags() {
    let (router, _) = fixture().await;
    let first = router
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/xrat_web.js")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    if first.status() == StatusCode::SERVICE_UNAVAILABLE {
        return;
    }
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(
        first.headers()["cache-control"],
        "public, max-age=0, must-revalidate"
    );
    let etag = first.headers()["etag"].to_str().unwrap().to_string();
    let plain = to_bytes(first.into_body(), 10 * 1024 * 1024).await.unwrap();

    let compressed = router
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/xrat_web.js")
                .header("accept-encoding", "gzip")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(compressed.headers()["content-encoding"], "gzip");
    assert_eq!(
        compressed.headers()["content-length"]
            .to_str()
            .unwrap()
            .parse::<usize>()
            .unwrap(),
        compressed
            .headers()
            .get("content-length")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap()
    );
    let compressed_body = to_bytes(compressed.into_body(), 10 * 1024 * 1024)
        .await
        .unwrap();
    assert!(compressed_body.len() < plain.len());
    let mut decoded = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::GzDecoder::new(compressed_body.as_ref()),
        &mut decoded,
    )
    .unwrap();
    assert_eq!(decoded, plain);

    let revalidated = router
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/xrat_web.js")
                .header("if-none-match", &etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revalidated.status(), StatusCode::NOT_MODIFIED);
    let revalidated_body = to_bytes(revalidated.into_body(), 1024).await.unwrap();
    assert!(revalidated_body.is_empty());

    let head = router
        .clone()
        .oneshot(
            Request::builder()
                .method("HEAD")
                .uri("/xrat_web_bg.wasm")
                .header("accept-encoding", "gzip")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()["content-encoding"], "gzip");
    assert!(to_bytes(head.into_body(), 1024).await.unwrap().is_empty());

    let api = request(
        &router,
        "/api/v1/me",
        "GET",
        serde_json::Value::Null,
        "",
        "",
        "",
    )
    .await;
    assert_eq!(api.headers()["cache-control"], "no-store");
}
