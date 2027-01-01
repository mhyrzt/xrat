use super::{load_single_node, persist_nodes};
use xrat_db::{Database, ImportSource, SourceKind};
use xrat_model::Protocol;

#[test]
fn parses_single_manual_config_as_raw_text_source() {
    let (source, node) =
        load_single_node("vless://uuid-123@example.com:443?type=ws&security=tls#Example%20Node")
            .expect("single config should parse");

    assert_eq!(source.kind, SourceKind::RawText);
    assert_eq!(node.protocol, Protocol::Vless);
    assert_eq!(node.address, "example.com");
}

#[test]
fn rejects_multiple_configs_for_add() {
    let err = load_single_node(
        "vless://uuid-123@example.com:443#One\nss://YWVzLTI1Ni1nY206c2VjcmV0@example.com:8388#Two",
    )
    .expect_err("multiple configs should fail");

    assert!(err.to_string().contains("exactly one"));
}

#[tokio::test]
async fn supplied_name_is_persisted_and_updates_existing_url() {
    let root = tempfile::tempdir().expect("temp directory should be created");
    let database = Database::connect(&xrat_db::DatabaseConnectionConfig::Sqlite {
        path: root.path().join("db.sqlite"),
    })
    .await
    .expect("database should connect");

    for name in ["First", "Second"] {
        let (_, node) =
            load_single_node("vless://uuid-123@example.com:443#One").expect("config should parse");
        let source = ImportSource {
            kind: SourceKind::Url,
            value: "https://example.com/sub".to_string(),
            name: None,
        };
        persist_nodes(&database, source, &[node], Some(name), None)
            .await
            .expect("import should persist");
    }

    let subscriptions = database
        .list_subscriptions()
        .await
        .expect("subscriptions should load");
    assert_eq!(subscriptions.len(), 1);
    assert_eq!(subscriptions[0].name.as_deref(), Some("Second"));
}

#[tokio::test]
async fn omitted_name_preserves_existing_import_behavior() {
    let root = tempfile::tempdir().expect("temp directory should be created");
    let database = Database::connect(&xrat_db::DatabaseConnectionConfig::Sqlite {
        path: root.path().join("db.sqlite"),
    })
    .await
    .expect("database should connect");
    let (_, node) =
        load_single_node("vless://uuid-123@example.com:443#One").expect("config should parse");
    let source = ImportSource {
        kind: SourceKind::Url,
        value: "https://example.com/sub".to_string(),
        name: None,
    };

    persist_nodes(&database, source, &[node], None, None)
        .await
        .expect("import should persist");

    let subscription = database
        .list_subscriptions()
        .await
        .expect("subscriptions should load")
        .pop()
        .expect("subscription should exist");
    assert_eq!(subscription.name, None);
}

#[tokio::test]
async fn local_npvt_and_npvs_files_decode_during_import_and_add() {
    use base64::Engine;
    let root = tempfile::tempdir().unwrap();
    let open = base64::engine::general_purpose::STANDARD
        .decode("TlBWTzEKeyJjb25maWdzIjogW3sibmFtZSI6ICJEZW1vIiwgImFkZHJlc3MiOiAiZXhhbXBsZS5jb20iLCAidjJyYXlQcm9maWxlIjogeyJjb25maWdUeXBlIjogIjUiLCAic2VydmVyIjogImV4YW1wbGUuY29tIiwgInNlcnZlclBvcnQiOiAiNDQzIiwgInBhc3N3b3JkIjogIm5wdnMxOk1EQXdNREF3TURBdE1EQXdNQzB3TURBd0xUQXdNREF0TURBd01EQXdNREF3TURBeCIsICJuZXR3b3JrIjogIndzIiwgInBhdGgiOiAiL3dzIiwgImhvc3QiOiAiY2RuLmV4YW1wbGUuY29tIiwgInNlY3VyaXR5IjogInRscyIsICJzbmkiOiAiY2RuLmV4YW1wbGUuY29tIiwgImZpbmdlclByaW50IjogImNocm9tZSIsICJyZW1hcmtzIjogIkRlbW8gVkxFU1MifX1dfQ==")
        .unwrap();
    let path = root.path().join("provider.npvs");
    std::fs::write(&path, open).unwrap();
    assert_eq!(
        super::load_nodes(path.to_str().unwrap()).unwrap().1.len(),
        1
    );
    assert_eq!(
        super::load_nodes_async(path.to_str().unwrap())
            .await
            .unwrap()
            .1
            .len(),
        1
    );
    let locked = base64::engine::general_purpose::STANDARD
        .decode("TlBWUwEAAADXeyJjb25maWdJZCI6ImNmZy1kZW1vIiwicG9saWN5Ijp7ImRpc3BsYXlNZXNzYWdlIjoiTG9ja2VkIG5vdGUifSwicGFzc3BocmFzZSI6eyJzYWx0IjoiWWx5Rzd5bzI5dkE2ZGpEY2sxZHJFdyIsIndyYXAiOiJZc2dNVDlWWFFwTE9NZEFQUUFqeFliT3FBTGxXVUJ6Z2xYM2dfbWowRUFKRXdlcUFKR2JBMVRmbzlHZm1HZTRqU1l3Q0lJZ0MwQlJyY2VVQSIsIml0ZXJzIjoxMDAwfX3Xd00PDD8h/Bb35bQAAAFqCQ/KZURuu5Uu1Hztm2Fhpxi9Ocdln78x5X0fn2SqfOF08qpRmi6kCZ1rjrxqfdIGE2TZtK8R+QeLplYpUS37Z8k/jySBTbZ1mFmsiJ8hsp3uh9arDtWKEWdUTIRnnhhUqSzxb5reiGffnoJkQXe9moUPITavH2BQfhNRGeylxjaB7Oe9oox1q0lz1/KsjnwC6gbsqnEEPdzqiRz24thtlv4kZMnVhTM/ToZghDo1LVNxNw+CbPimaaMy1PvIP1j0x4evOdy6/IQfVdwgAgg6UmnAMGdWm2IzdKWdPCoVC8Mn+VAnd8qlgbOMQKm2yl5BmIOgav6y1HRriEz9oKClaxnLClO+bOsUufWbJW8r1l8kuHgTduh2SQuTvgzbIuTMLGZVIBAnJ0hex0E2lwBNpnj9EJ99XRyG+wASzRnbVoKlk7JC7Z4GLm9/HcT4WbFn6p3ruTqYQ1QAY8aokUKb9KBJN9J/WF++Y1c=")
        .unwrap();
    let locked_path = root.path().join("locked.npvs");
    std::fs::write(&locked_path, locked).unwrap();
    let (_, node) =
        super::load_single_node_with_password(locked_path.to_str().unwrap(), Some("secret-pass"))
            .unwrap();
    assert_eq!(node.protocol, Protocol::Vless);
}

#[tokio::test]
async fn local_plain_and_base64_http_nodes_are_parsed_without_fetching() {
    use base64::Engine;
    let root = tempfile::tempdir().unwrap();
    let text = "https://example.invalid:443#TLS\nhttp://example.invalid:8080#Plain";
    for payload in [
        text.to_string(),
        base64::engine::general_purpose::STANDARD.encode(text),
    ] {
        let path = root.path().join("nodes.txt");
        std::fs::write(&path, payload).unwrap();
        assert_eq!(
            super::load_nodes(path.to_str().unwrap()).unwrap().1.len(),
            2
        );
        assert_eq!(
            super::load_nodes_async(path.to_str().unwrap())
                .await
                .unwrap()
                .1
                .len(),
            2
        );
    }
}
