use super::*;
use xrat_web::types::{Action, Job, NapsternetRequest, NapsternetResult};

const NPVS_OPEN_BASE64: &str = "TlBWTzEKeyJjb25maWdzIjogW3sibmFtZSI6ICJEZW1vIiwgImFkZHJlc3MiOiAiZXhhbXBsZS5jb20iLCAidjJyYXlQcm9maWxlIjogeyJjb25maWdUeXBlIjogIjUiLCAic2VydmVyIjogImV4YW1wbGUuY29tIiwgInNlcnZlclBvcnQiOiAiNDQzIiwgInBhc3N3b3JkIjogIm5wdnMxOk1EQXdNREF3TURBdE1EQXdNQzB3TURBd0xUQXdNREF0TURBd01EQXdNREF3TURBeCIsICJuZXR3b3JrIjogIndzIiwgInBhdGgiOiAiL3dzIiwgImhvc3QiOiAiY2RuLmV4YW1wbGUuY29tIiwgInNlY3VyaXR5IjogInRscyIsICJzbmkiOiAiY2RuLmV4YW1wbGUuY29tIiwgImZpbmdlclByaW50IjogImNocm9tZSIsICJyZW1hcmtzIjogIkRlbW8gVkxFU1MifX1dfQ==";

#[tokio::test]
async fn webui_napsternet_tool_decodes_without_importing() {
    let (router, state) = fixture().await;
    let context = state.web.as_ref().unwrap().context.as_ref().unwrap();
    std::fs::write(&context.runtime_paths.config_path, "").unwrap();
    let (cookie, me) = login(&router, "admin", fixture_admin_password()).await;
    let response = request(
        &router,
        "/api/v1/tools/napsternet",
        "POST",
        serde_json::to_value(NapsternetRequest {
            input: String::new(),
            content_base64: Some(NPVS_OPEN_BASE64.into()),
            filename: Some("sample.npvs".into()),
            password: None,
        })
        .unwrap(),
        &cookie,
        &me.csrf_token,
        "http://127.0.0.1:18203",
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let result: NapsternetResult =
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(result.format, "npvs_open");
    assert_eq!(result.links.len(), 1);
    assert!(result.links[0].starts_with("vless://"));
    assert!(
        state
            .db
            .list_configs(&Default::default())
            .await
            .unwrap()
            .is_empty()
    );
    assert!(state.db.list_subscriptions().await.unwrap().is_empty());
}

#[tokio::test]
async fn http_import_and_refresh_preserve_shared_naming_rules() {
    let (router, state) = fixture().await;
    let context = state.web.as_ref().unwrap().context.as_ref().unwrap();
    std::fs::write(&context.runtime_paths.config_path, "").unwrap();
    let (url, server) = crate::app::tests::fixtures::named_subscription_url(3).await;
    let (cookie, me) = login(&router, "admin", fixture_admin_password()).await;
    for (action, expected) in [
        (
            Action::Import {
                input: url.clone(),
                name: None,
                password: None,
                filename: None,
                content_base64: None,
            },
            "ServerProvider",
        ),
        (
            Action::Import {
                input: url,
                name: Some("sub-work".into()),
                password: None,
                filename: None,
                content_base64: None,
            },
            "sub-work",
        ),
        (Action::Refresh { id: None }, "sub-work"),
    ] {
        let response = request(
            &router,
            "/api/v1/actions",
            "POST",
            serde_json::to_value(action).unwrap(),
            &cookie,
            &me.csrf_token,
            "http://127.0.0.1:18203",
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let job: Job =
            serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                let current = state
                    .db
                    .web_jobs()
                    .await
                    .unwrap()
                    .into_iter()
                    .find(|record| record.id == job.id)
                    .unwrap();
                if current.state != "running" {
                    assert_eq!(current.state, "succeeded", "{:?}", current.result);
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        let stored = state.db.list_subscriptions().await.unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].name.as_deref(), Some(expected));
    }
    server.await.unwrap();
}
