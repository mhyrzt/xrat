use super::checksum::*;
use super::prelude::*;

pub(crate) async fn backfill_sqlite_config_extensions(pool: &SqlitePool) -> crate::Result<()> {
    let mut transaction = pool.begin().await?;
    let rows = sqlx::query(
        "SELECT id, raw_config FROM configs \
         WHERE dedup_key LIKE 'v1%' \
            OR instr(raw_config, ?1) > 0 \
            OR instr(raw_config, ?2) > 0 \
            OR instr(COALESCE(extensions_json, ''), ?3) > 0 \
            OR instr(COALESCE(extensions_json, ''), ?4) > 0 \
            OR (protocol = 'ss' AND raw_config LIKE 'ss://________-____-____-____-____________@%') \
         ORDER BY id",
    )
    .bind("&amp;")
    .bind(r"\u0026")
    .bind("amp;")
    .bind(r"\u0026")
    .fetch_all(&mut *transaction)
    .await?;
    for row in rows {
        let id: i64 = row.get("id");
        let raw_config: String = row.get("raw_config");
        let Some(node) = xrat_config::parse_link(&raw_config).ok().flatten() else {
            continue;
        };
        let extensions_json = node
            .extensions
            .as_ref()
            .and_then(|extensions| serde_json::to_string(extensions).ok());
        let canonical_key = node.dedup_key_string();
        let occupied_by = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM configs WHERE dedup_key = ?1 AND id <> ?2 LIMIT 1",
        )
        .bind(&canonical_key)
        .bind(id)
        .fetch_optional(&mut *transaction)
        .await?;
        let dedup_key = collision_safe_dedup_key(id, canonical_key, occupied_by);
        sqlx::query(
            "UPDATE configs SET protocol = ?1, address = ?2, port = ?3, username = ?4, \
             uuid = ?5, password = ?6, method = ?7, network = ?8, tls = ?9, sni = ?10, \
             host = ?11, path = ?12, raw_config = ?13, extensions_json = ?14, \
             dedup_key = ?15 WHERE id = ?16",
        )
        .bind(node.protocol.as_str())
        .bind(&node.address)
        .bind(i64::from(node.port))
        .bind(&node.username)
        .bind(&node.uuid)
        .bind(&node.password)
        .bind(&node.method)
        .bind(&node.network)
        .bind(&node.tls)
        .bind(&node.sni)
        .bind(&node.host)
        .bind(&node.path)
        .bind(&node.raw_config)
        .bind(extensions_json)
        .bind(dedup_key)
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub(crate) async fn backfill_postgres_config_extensions(pool: &PgPool) -> crate::Result<()> {
    let mut transaction = pool.begin().await?;
    let rows = sqlx::query(
        "SELECT id, raw_config FROM configs \
         WHERE dedup_key LIKE 'v1%' \
            OR strpos(raw_config, $1) > 0 \
            OR strpos(raw_config, $2) > 0 \
            OR strpos(COALESCE(extensions_json, ''), $3) > 0 \
            OR strpos(COALESCE(extensions_json, ''), $4) > 0 \
            OR (protocol = 'ss' AND raw_config LIKE 'ss://________-____-____-____-____________@%') \
         ORDER BY id FOR UPDATE",
    )
    .bind("&amp;")
    .bind(r"\u0026")
    .bind("amp;")
    .bind(r"\u0026")
    .fetch_all(&mut *transaction)
    .await?;
    for row in rows {
        let id: i64 = row.get("id");
        let raw_config: String = row.get("raw_config");
        let Some(node) = xrat_config::parse_link(&raw_config).ok().flatten() else {
            continue;
        };
        let extensions_json = node
            .extensions
            .as_ref()
            .and_then(|extensions| serde_json::to_string(extensions).ok());
        let canonical_key = node.dedup_key_string();
        let occupied_by = sqlx::query_scalar::<_, i64>(
            "SELECT id FROM configs WHERE dedup_key = $1 AND id <> $2 LIMIT 1",
        )
        .bind(&canonical_key)
        .bind(id)
        .fetch_optional(&mut *transaction)
        .await?;
        let dedup_key = collision_safe_dedup_key(id, canonical_key, occupied_by);
        sqlx::query(
            "UPDATE configs SET protocol = $1, address = $2, port = $3, username = $4, \
             uuid = $5, password = $6, method = $7, network = $8, tls = $9, sni = $10, \
             host = $11, path = $12, raw_config = $13, extensions_json = $14, \
             dedup_key = $15 WHERE id = $16",
        )
        .bind(node.protocol.as_str())
        .bind(&node.address)
        .bind(i32::from(node.port))
        .bind(&node.username)
        .bind(&node.uuid)
        .bind(&node.password)
        .bind(&node.method)
        .bind(&node.network)
        .bind(&node.tls)
        .bind(&node.sni)
        .bind(&node.host)
        .bind(&node.path)
        .bind(&node.raw_config)
        .bind(extensions_json)
        .bind(dedup_key)
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}
