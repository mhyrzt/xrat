use super::*;

const NPVS_OPEN_BASE64: &str = "TlBWTzEKeyJjb25maWdzIjogW3sibmFtZSI6ICJEZW1vIiwgImFkZHJlc3MiOiAiZXhhbXBsZS5jb20iLCAidjJyYXlQcm9maWxlIjogeyJjb25maWdUeXBlIjogIjUiLCAic2VydmVyIjogImV4YW1wbGUuY29tIiwgInNlcnZlclBvcnQiOiAiNDQzIiwgInBhc3N3b3JkIjogIm5wdnMxOk1EQXdNREF3TURBdE1EQXdNQzB3TURBd0xUQXdNREF0TURBd01EQXdNREF3TURBeCIsICJuZXR3b3JrIjogIndzIiwgInBhdGgiOiAiL3dzIiwgImhvc3QiOiAiY2RuLmV4YW1wbGUuY29tIiwgInNlY3VyaXR5IjogInRscyIsICJzbmkiOiAiY2RuLmV4YW1wbGUuY29tIiwgImZpbmdlclByaW50IjogImNocm9tZSIsICJyZW1hcmtzIjogIkRlbW8gVkxFU1MifX1dfQ==";
const NPVS_GEN1_PASSWORD_BASE64: &str = "TlBWUwEAAADXeyJjb25maWdJZCI6ImNmZy1kZW1vIiwicG9saWN5Ijp7ImRpc3BsYXlNZXNzYWdlIjoiTG9ja2VkIG5vdGUifSwicGFzc3BocmFzZSI6eyJzYWx0IjoiWWx5Rzd5bzI5dkE2ZGpEY2sxZHJFdyIsIndyYXAiOiJZc2dNVDlWWFFwTE9NZEFQUUFqeFliT3FBTGxXVUJ6Z2xYM2dfbWowRUFKRXdlcUFKR2JBMVRmbzlHZm1HZTRqU1l3Q0lJZ0MwQlJyY2VVQSIsIml0ZXJzIjoxMDAwfX3Xd00PDD8h/Bb35bQAAAFqCQ/KZURuu5Uu1Hztm2Fhpxi9Ocdln78x5X0fn2SqfOF08qpRmi6kCZ1rjrxqfdIGE2TZtK8R+QeLplYpUS37Z8k/jySBTbZ1mFmsiJ8hsp3uh9arDtWKEWdUTIRnnhhUqSzxb5reiGffnoJkQXe9moUPITavH2BQfhNRGeylxjaB7Oe9oox1q0lz1/KsjnwC6gbsqnEEPdzqiRz24thtlv4kZMnVhTM/ToZghDo1LVNxNw+CbPimaaMy1PvIP1j0x4evOdy6/IQfVdwgAgg6UmnAMGdWm2IzdKWdPCoVC8Mn+VAnd8qlgbOMQKm2yl5BmIOgav6y1HRriEz9oKClaxnLClO+bOsUufWbJW8r1l8kuHgTduh2SQuTvgzbIuTMLGZVIBAnJ0hex0E2lwBNpnj9EJ99XRyG+wASzRnbVoKlk7JC7Z4GLm9/HcT4WbFn6p3ruTqYQ1QAY8aokUKb9KBJN9J/WF++Y1c=";

#[tokio::test]
async fn browser_import_decodes_npvs_uploads_and_password_protected_inputs() {
    let (context, _root) = app::tests::TestAppBuilder::new("web-import-npvs")
        .build_with_root()
        .await;
    std::fs::write(&context.runtime_paths.config_path, "").unwrap();
    let flag = xrat_support::cancel::CancellationFlag::new();
    execute(
        &context,
        Action::Import {
            input: String::new(),
            name: Some("Decoded".into()),
            password: None,
            filename: Some("open.npvs".into()),
            content_base64: Some(NPVS_OPEN_BASE64.into()),
        },
        &flag,
        "test",
    )
    .await
    .unwrap();
    let configs = context.db.list_configs(&Default::default()).await.unwrap();
    assert_eq!(configs.len(), 1);
    assert_eq!(configs[0].protocol, "vless");

    let missing = execute(
        &context,
        Action::Import {
            input: String::new(),
            name: None,
            password: None,
            filename: Some("locked.npvs".into()),
            content_base64: Some(NPVS_GEN1_PASSWORD_BASE64.into()),
        },
        &flag,
        "test",
    )
    .await
    .unwrap_err();
    assert!(
        missing.to_string().contains("password-protected"),
        "{missing}"
    );
    assert!(missing.to_string().contains("Locked note"), "{missing}");

    let wrong = execute(
        &context,
        Action::Import {
            input: String::new(),
            name: None,
            password: Some("wrong".into()),
            filename: Some("locked.npvs".into()),
            content_base64: Some(NPVS_GEN1_PASSWORD_BASE64.into()),
        },
        &flag,
        "test",
    )
    .await
    .unwrap_err();
    assert!(wrong.to_string().contains("incorrect"), "{wrong}");

    execute(
        &context,
        Action::Import {
            input: String::new(),
            name: None,
            password: Some("secret-pass".into()),
            filename: Some("locked.npvs".into()),
            content_base64: Some(NPVS_GEN1_PASSWORD_BASE64.into()),
        },
        &flag,
        "test",
    )
    .await
    .unwrap();
    assert_eq!(context.db.list_subscriptions().await.unwrap().len(), 2);
}

#[tokio::test]
async fn browser_import_downloads_and_decodes_npvs_url() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (context, _root) = app::tests::TestAppBuilder::new("web-import-npvs-url")
        .build_with_root()
        .await;
    std::fs::write(&context.runtime_paths.config_path, "").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/provider.npvs", listener.local_addr().unwrap());
    let body = NPVS_GEN1_PASSWORD_BASE64.to_string();
    let server = tokio::spawn(async move {
        use base64::Engine;
        let body = base64::engine::general_purpose::STANDARD
            .decode(body)
            .unwrap();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(socket.read_u8().await.unwrap());
        }
        socket.write_all(response.as_bytes()).await.unwrap();
        socket.write_all(&body).await.unwrap();
    });
    let flag = xrat_support::cancel::CancellationFlag::new();
    let result = execute(
        &context,
        Action::Import {
            input: url,
            name: Some("Downloaded".into()),
            password: Some("secret-pass".into()),
            filename: None,
            content_base64: None,
        },
        &flag,
        "test",
    )
    .await
    .unwrap();
    assert!(result.contains("Imported 1"));
    server.await.unwrap();
    let configs = context.db.list_configs(&Default::default()).await.unwrap();
    assert_eq!(configs.len(), 1);
    assert_eq!(configs[0].protocol, "vless");
}

#[tokio::test]
async fn browser_import_preserves_json_rejection_and_does_not_read_server_files() {
    let (context, root) = app::tests::TestAppBuilder::new("web-import")
        .build_with_root()
        .await;
    std::fs::write(&context.runtime_paths.config_path, "").unwrap();
    let flag = xrat_support::cancel::CancellationFlag::new();
    let result = execute(
        &context,
        Action::Import {
            input: "{\"outbounds\":[]}".into(),
            name: None,
            password: None,
            filename: None,
            content_base64: None,
        },
        &flag,
        "test",
    )
    .await;
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("local CLI/TUI import")
    );
    let file = root.path().join("private-subscription.txt");
    std::fs::write(
        &file,
        "vless://11111111-1111-1111-1111-111111111111@example.test:443?security=tls",
    )
    .unwrap();
    let result = execute(
        &context,
        Action::Import {
            input: file.display().to_string(),
            name: None,
            password: None,
            filename: None,
            content_base64: None,
        },
        &flag,
        "test",
    )
    .await;
    assert!(matches!(result, Err(app::AppError::NoSupportedConfig)));
    assert!(
        context
            .db
            .list_configs(&Default::default())
            .await
            .unwrap()
            .is_empty()
    );
}
