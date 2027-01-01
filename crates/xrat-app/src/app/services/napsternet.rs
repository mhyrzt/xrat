use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use xrat_config::napsternet::NapsternetDecoded;
use xrat_db::{ImportSource, ImportSummary, SourceKind};
use xrat_support::url::looks_like_url;
use xrat_web::types::{NapsternetRequest, NapsternetResult};

use crate::app::{AppError, Result, context::AppContext, import};

pub(crate) struct NapsternetImportOutcome {
    pub decoded: NapsternetDecoded,
    pub summary: ImportSummary,
}

pub(crate) async fn import(
    context: &AppContext,
    request: &NapsternetRequest,
) -> Result<NapsternetImportOutcome> {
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

    let (source, bytes, decode_filename) = if let Some(encoded) = request
        .content_base64
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        let bytes = STANDARD
            .decode(encoded.split_whitespace().collect::<String>().as_bytes())
            .map_err(|_| AppError::InvalidArgument("uploaded file is not valid base64".into()))?;
        let value = filename.clone().unwrap_or_else(|| "web upload".into());
        let source = ImportSource {
            kind: SourceKind::File,
            value: value.clone(),
            name: filename.clone(),
        };
        (source, bytes, filename.clone())
    } else if input.is_empty() {
        return Err(AppError::InvalidArgument(
            "provide an NPVT/NPVS file, link, or encoded content".into(),
        ));
    } else if looks_like_url(input) {
        let (source, bytes) = import::load_subscription_input(input, &Default::default()).await?;
        let decode_filename = filename
            .clone()
            .or_else(|| super::catalog_import::source_filename(&source));
        (source, bytes, decode_filename)
    } else {
        let source = ImportSource {
            kind: SourceKind::RawText,
            value: "web upload".into(),
            name: filename.clone(),
        };
        (source, input.as_bytes().to_vec(), filename.clone())
    };

    let decoded = import::decode_napsternet(&bytes, decode_filename.as_deref(), password)?;
    let nodes = import::nodes_from_napsternet(&decoded)?;
    let summary = super::catalog_import::persist_nodes(
        context,
        source,
        &nodes,
        request.name.as_deref(),
        None,
    )
    .await?;
    Ok(NapsternetImportOutcome { decoded, summary })
}

pub(crate) fn response(outcome: NapsternetImportOutcome) -> NapsternetResult {
    NapsternetResult {
        format: outcome.decoded.format.as_str().to_string(),
        links: outcome.decoded.links,
        raw_blocks: outcome.decoded.raw_blocks,
        creator_message: outcome.decoded.creator_message,
        imported_configs: outcome.summary.imported_configs,
        total_configs: outcome.summary.total_configs,
    }
}
