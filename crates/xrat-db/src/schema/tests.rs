use super::checksum::*;
use super::init::*;
use super::prelude::*;
use super::repair::*;

use sqlx::sqlite::SqlitePoolOptions;
use std::collections::BTreeMap;

/// A semantically identical but differently formatted version of a
/// migration: comments stripped and whitespace collapsed. Its raw checksum
/// differs from the file while its normalized checksum matches, simulating a
/// reformat.
fn reformatted_sql(version: i64) -> String {
    normalize_sql(&file_sql_sqlite(version))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn file_raw_sqlite(version: i64) -> Vec<u8> {
    SQLITE_MIGRATOR
        .iter()
        .find(|migration| {
            migration.version == version && !migration.migration_type.is_down_migration()
        })
        .expect("migration version should exist")
        .checksum
        .to_vec()
}

fn file_sql_sqlite(version: i64) -> String {
    SQLITE_MIGRATOR
        .iter()
        .find(|migration| {
            migration.version == version && !migration.migration_type.is_down_migration()
        })
        .expect("migration version should exist")
        .sql
        .to_string()
}

/// Map each up migration's version to its hex-encoded *normalized* checksum.
/// Normalized values are stable under cosmetic reformatting, so the manifest
/// only changes when a migration's meaning changes or a migration is added.
/// Down migrations are not tracked in `_sqlx_migrations`, so they are skipped.
fn migration_checksums(migrator: &sqlx::migrate::Migrator) -> BTreeMap<String, String> {
    migrator
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .map(|migration| {
            (
                migration.version.to_string(),
                hex(&normalized_checksum(&migration.sql)),
            )
        })
        .collect()
}

const MIGRATION_MANIFEST_PATH: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/checksums.json");

async fn memory_pool() -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("in-memory sqlite should connect")
}

#[tokio::test]
async fn sqlite_migrations_apply_cleanly() {
    let pool = memory_pool().await;
    init_sqlite(&pool)
        .await
        .expect("migrations should apply cleanly on a fresh database");
}

#[tokio::test]
async fn sqlite_migrations_are_idempotent() {
    let pool = memory_pool().await;
    init_sqlite(&pool).await.expect("first migration run");
    init_sqlite(&pool)
        .await
        .expect("re-running the migrator must be a no-op, not an error");
}

#[tokio::test]
async fn sqlite_init_backfills_config_extensions_and_v2_dedup_key() {
    let pool = memory_pool().await;
    init_sqlite(&pool).await.expect("first migration run");
    let raw_config = "vless://2f2d0c0d-334b-4f0a-8a42-d090618c9f55@example.com:443?type=ws&security=tls&foo=bar#legacy";
    sqlx::query(
        "INSERT INTO configs (dedup_key, protocol, address, port, uuid, network, tls, name, raw_config) VALUES ('v1|legacy', 'vless', 'example.com', 443, '2f2d0c0d-334b-4f0a-8a42-d090618c9f55', 'ws', 'tls', 'legacy', ?)",
    )
    .bind(raw_config)
    .execute(&pool)
    .await
    .expect("legacy config should insert");

    init_sqlite(&pool).await.expect("backfill should succeed");

    let (dedup_key, extensions_json): (String, Option<String>) =
        sqlx::query_as("SELECT dedup_key, extensions_json FROM configs")
            .fetch_one(&pool)
            .await
            .expect("backfilled config should load");
    assert!(dedup_key.starts_with("v2|"));
    assert_eq!(extensions_json.as_deref(), Some(r#"{"foo":"bar"}"#));
}

#[tokio::test]
async fn sqlite_backfill_preserves_legacy_rows_with_colliding_v2_keys() {
    let pool = memory_pool().await;
    init_sqlite(&pool).await.expect("first migration run");
    let raw_config = "vless://2f2d0c0d-334b-4f0a-8a42-d090618c9f55@example.com:443?type=ws&security=tls&foo=bar#legacy";
    for legacy_key in ["v1|legacy-a", "v1|legacy-b"] {
        sqlx::query(
            "INSERT INTO configs (dedup_key, protocol, address, port, uuid, network, tls, name, raw_config) VALUES (?, 'vless', 'example.com', 443, '2f2d0c0d-334b-4f0a-8a42-d090618c9f55', 'ws', 'tls', 'legacy', ?)",
        )
        .bind(legacy_key)
        .bind(raw_config)
        .execute(&pool)
        .await
        .expect("legacy config should insert");
    }

    init_sqlite(&pool)
        .await
        .expect("colliding backfill should preserve both rows");

    let rows: Vec<(i64, String, Option<String>)> =
        sqlx::query_as("SELECT id, dedup_key, extensions_json FROM configs ORDER BY id")
            .fetch_all(&pool)
            .await
            .expect("backfilled configs should load");
    assert_eq!(rows.len(), 2);
    assert!(rows[0].1.starts_with("v2|"));
    assert_eq!(
        rows[1].1,
        format!("v2-legacy|id={}|{}", rows[1].0, rows[0].1)
    );
    assert!(
        rows.iter()
            .all(|row| row.2.as_deref() == Some(r#"{"foo":"bar"}"#))
    );

    init_sqlite(&pool)
        .await
        .expect("collision repair should be idempotent");
    let keys: Vec<String> = sqlx::query_scalar("SELECT dedup_key FROM configs ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("dedup keys should load");
    assert_eq!(keys, vec![rows[0].1.clone(), rows[1].1.clone()]);
}

#[tokio::test]
async fn sqlite_backfill_repairs_escaped_links_and_recomputes_columns() {
    let pool = memory_pool().await;
    init_sqlite(&pool).await.expect("first migration run");
    let raw_config = "vless://2f2d0c0d-334b-4f0a-8a42-d090618c9f55@example.com:443?security=reality&amp;pbk=key&amp;sid=abcd&amp;type=tcp#escaped";
    sqlx::query(
        "INSERT INTO configs (dedup_key, protocol, address, port, uuid, network, name, raw_config) VALUES ('v2|legacy', 'vless', 'example.com', 443, '2f2d0c0d-334b-4f0a-8a42-d090618c9f55', 'tcp', 'escaped', ?)",
    )
    .bind(raw_config)
    .execute(&pool)
    .await
    .expect("escaped config should insert");

    init_sqlite(&pool)
        .await
        .expect("escaped config repair should succeed");

    let (tls, extensions_json, stored_raw): (Option<String>, Option<String>, String) =
        sqlx::query_as("SELECT tls, extensions_json, raw_config FROM configs")
            .fetch_one(&pool)
            .await
            .expect("repaired config should load");
    assert_eq!(tls.as_deref(), Some("reality"));
    let extensions: serde_json::Value =
        serde_json::from_str(extensions_json.as_deref().unwrap()).unwrap();
    assert_eq!(extensions["pbk"], "key");
    assert_eq!(extensions["sid"], "abcd");
    assert!(!stored_raw.contains("&amp;"));
    assert!(stored_raw.contains("&pbk=key"));

    init_sqlite(&pool)
        .await
        .expect("repair should be idempotent");
}

#[tokio::test]
async fn sqlite_backfill_recovers_partially_migrated_collision() {
    let pool = memory_pool().await;
    init_sqlite(&pool).await.expect("first migration run");
    let raw_config = "vless://2f2d0c0d-334b-4f0a-8a42-d090618c9f55@example.com:443?type=ws&security=tls&foo=bar#legacy";
    let canonical_key = xrat_config::parse_link(raw_config)
        .expect("link should parse")
        .expect("link should produce a node")
        .dedup_key_string();
    for dedup_key in [&canonical_key, "v1|remaining"] {
        sqlx::query(
            "INSERT INTO configs (dedup_key, protocol, address, port, uuid, network, tls, name, raw_config) VALUES (?, 'vless', 'example.com', 443, '2f2d0c0d-334b-4f0a-8a42-d090618c9f55', 'ws', 'tls', 'legacy', ?)",
        )
        .bind(dedup_key)
        .bind(raw_config)
        .execute(&pool)
        .await
        .expect("config should insert");
    }

    init_sqlite(&pool)
        .await
        .expect("partially migrated collision should recover");

    let rows: Vec<(i64, String)> = sqlx::query_as("SELECT id, dedup_key FROM configs ORDER BY id")
        .fetch_all(&pool)
        .await
        .expect("configs should load");
    assert_eq!(rows[0].1, canonical_key);
    assert_eq!(
        rows[1].1,
        format!("v2-legacy|id={}|{}", rows[1].0, rows[0].1)
    );
}

async fn seed_migrations_table(pool: &SqlitePool) {
    sqlx::query(
        "CREATE TABLE _sqlx_migrations (version INTEGER PRIMARY KEY, description TEXT NOT NULL, installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, success BOOLEAN NOT NULL, checksum BLOB NOT NULL, execution_time BIGINT NOT NULL)",
    )
    .execute(pool)
    .await
    .expect("create migrations table");
}

async fn insert_applied(pool: &SqlitePool, version: i64, checksum: &[u8]) {
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (?, ?, 1, ?, 0)",
    )
    .bind(version)
    .bind(format!("migration {version}"))
    .bind(checksum)
    .execute(pool)
    .await
    .expect("seed applied migration");
}

async fn applied_checksum(pool: &SqlitePool, version: i64) -> Vec<u8> {
    sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version = ?")
        .bind(version)
        .fetch_one(pool)
        .await
        .expect("fetch applied checksum")
}

#[test]
fn normalization_ignores_formatting() {
    let reformatted = reformatted_sql(19);
    assert_eq!(
        normalized_checksum(&reformatted),
        normalized_checksum(&file_sql_sqlite(19)),
    );
    assert_ne!(
        sqlx_checksum(&reformatted),
        file_raw_sqlite(19),
        "raw checksums should still differ; only the normalized form is stable",
    );
}

#[tokio::test]
async fn heals_reformatted_migration_for_legacy_db_without_norm_record() {
    // The exact incident: migration 19 was applied with the old formatting,
    // then the file was reformatted. A database that predates the norm table
    // must still recover.
    let pool = memory_pool().await;
    seed_migrations_table(&pool).await;
    insert_applied(&pool, 19, &sqlx_checksum(&reformatted_sql(19))).await;

    repair_checksums_sqlite(&pool)
        .await
        .expect("formatting-only repair should succeed");

    assert_eq!(applied_checksum(&pool, 19).await, file_raw_sqlite(19));
}

#[tokio::test]
async fn heals_formatting_change_when_normalized_checksum_matches() {
    let pool = memory_pool().await;
    seed_migrations_table(&pool).await;
    insert_applied(&pool, 19, &file_raw_sqlite(19)).await;
    // First pass records the normalized checksum for the in-sync migration.
    repair_checksums_sqlite(&pool).await.expect("record norm");

    // Now the migration appears reformatted: same meaning, different raw.
    sqlx::query("UPDATE _sqlx_migrations SET checksum = ? WHERE version = ?")
        .bind(sqlx_checksum(&reformatted_sql(19)))
        .bind(19_i64)
        .execute(&pool)
        .await
        .expect("simulate reformat");

    repair_checksums_sqlite(&pool)
        .await
        .expect("formatting heal should succeed");
    assert_eq!(applied_checksum(&pool, 19).await, file_raw_sqlite(19));
}

#[tokio::test]
async fn rejects_semantic_change_to_applied_migration() {
    let pool = memory_pool().await;
    seed_migrations_table(&pool).await;
    let old_sql = "CREATE TABLE legacy_only (id INTEGER);";
    insert_applied(&pool, 19, &sqlx_checksum(old_sql)).await;
    sqlx::query(NORM_TABLE_SQLITE)
        .execute(&pool)
        .await
        .expect("create norm table");
    record_norm_sqlite(&pool, 19, &normalized_checksum(old_sql))
        .await
        .expect("record old norm");

    let err = repair_checksums_sqlite(&pool)
        .await
        .expect_err("semantic change must be rejected");
    assert!(format!("{err}").contains("not just formatting"));
}

/// Guard against changing the *meaning* of an applied/released migration.
/// The manifest pins each migration's normalized checksum, so reformatting a
/// migration does not trip this test; only a semantic edit or a new
/// migration does, forcing a conscious manifest regeneration.
#[test]
fn migration_files_match_committed_checksum_manifest() {
    let mut current = BTreeMap::new();
    current.insert("sqlite".to_string(), migration_checksums(&SQLITE_MIGRATOR));
    current.insert(
        "postgres".to_string(),
        migration_checksums(&POSTGRES_MIGRATOR),
    );

    if std::env::var_os("UPDATE_MIGRATION_MANIFEST").is_some() {
        let mut json = serde_json::to_string_pretty(&current).expect("serialize manifest");
        json.push('\n');
        std::fs::write(MIGRATION_MANIFEST_PATH, json).expect("write migration manifest");
        return;
    }

    let raw = std::fs::read_to_string(MIGRATION_MANIFEST_PATH).unwrap_or_else(|err| {
        panic!(
            "missing migration checksum manifest at {MIGRATION_MANIFEST_PATH}: {err}. \
             Generate it with `UPDATE_MIGRATION_MANIFEST=1 cargo test \
             migration_files_match_committed_checksum_manifest`."
        )
    });
    let committed: BTreeMap<String, BTreeMap<String, String>> =
        serde_json::from_str(&raw).expect("parse migration manifest");

    let mut problems = Vec::new();
    for backend in ["sqlite", "postgres"] {
        let expected = committed.get(backend).cloned().unwrap_or_default();
        let actual = current.get(backend).cloned().unwrap_or_default();
        for (version, checksum) in &actual {
            match expected.get(version) {
                Some(committed_checksum) if committed_checksum == checksum => {}
                Some(_) => problems.push(format!(
                    "{backend} migration {version} changed meaning (not just formatting)"
                )),
                None => problems.push(format!(
                    "{backend} migration {version} is new and not yet in the manifest"
                )),
            }
        }
        for version in expected.keys() {
            if !actual.contains_key(version) {
                problems.push(format!(
                    "{backend} migration {version} is in the manifest but the file is gone"
                ));
            }
        }
    }

    assert!(
        problems.is_empty(),
        "migration checksum manifest is out of date:\n  {}\n\n\
         Reformatting a migration is fine and will not trip this test. If you changed a \
         migration's meaning, never do that to an applied/released migration: add a new \
         ordered migration instead. If you added a new migration (or the change is \
         intentional and no database has applied it), regenerate the manifest with \
         `UPDATE_MIGRATION_MANIFEST=1 cargo test migration_files_match_committed_checksum_manifest`.",
        problems.join("\n  ")
    );
}
