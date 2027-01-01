use crate::app::AppError;
use crate::app::input::source::{read_input, read_input_async};
use xrat_config::napsternet::{self, NapsternetDecoded, NapsternetError};
use xrat_config::parse_text;
use xrat_db::ImportSource;
use xrat_db::SourceKind;
use xrat_db::{Database, ImportSummary};
use xrat_model::Node;
use xrat_support::decode::decode_or_raw_text;
use xrat_support::url::looks_like_url;

pub(crate) mod naming;
mod subscription;
pub use subscription::import_subscription;
pub(crate) use subscription::{load_subscription_input, parse_request_headers};

pub fn load_nodes(input: &str) -> crate::app::Result<(ImportSource, Vec<Node>)> {
    let (source, input_data) = read_input(input)?;
    let filename = source.name.clone();
    let nodes = parse_nodes_with_options(&input_data, filename.as_deref(), None)?;
    Ok((source, nodes))
}

pub async fn load_nodes_async(input: &str) -> crate::app::Result<(ImportSource, Vec<Node>)> {
    let (source, input_data) = read_input_async(input).await?;
    let filename = source.name.clone();
    let nodes = parse_nodes_with_options(&input_data, filename.as_deref(), None)?;
    Ok((source, nodes))
}

pub(crate) fn parse_nodes(input_data: &[u8]) -> crate::app::Result<Vec<Node>> {
    parse_nodes_with_options(input_data, None, None)
}

pub(crate) fn parse_nodes_with_options(
    input_data: &[u8],
    filename: Option<&str>,
    password: Option<&str>,
) -> crate::app::Result<Vec<Node>> {
    if let Some(nodes) = parse_napsternet_if_detected(input_data, filename, password)? {
        return Ok(nodes);
    }
    parse_plain_nodes(input_data)
}

pub(crate) fn parse_napsternet_if_detected(
    input_data: &[u8],
    filename: Option<&str>,
    password: Option<&str>,
) -> crate::app::Result<Option<Vec<Node>>> {
    if !napsternet::looks_like_napsternet(input_data, filename) {
        return Ok(None);
    }
    let decoded = napsternet::decode(input_data, filename, password).map_err(napsternet_error)?;
    Ok(Some(nodes_from_napsternet(&decoded)?))
}

pub(crate) fn decode_napsternet(
    input_data: &[u8],
    filename: Option<&str>,
    password: Option<&str>,
) -> crate::app::Result<NapsternetDecoded> {
    if !napsternet::looks_like_napsternet(input_data, filename) {
        return Err(AppError::InvalidArgument(
            "input is not a supported NPVT/NPVS file".into(),
        ));
    }
    napsternet::decode(input_data, filename, password).map_err(napsternet_error)
}

pub(crate) fn nodes_from_napsternet(decoded: &NapsternetDecoded) -> crate::app::Result<Vec<Node>> {
    if decoded.links.is_empty() {
        return Err(AppError::NoSupportedConfig);
    }
    let nodes = parse_text(&decoded.links.join("\n"));
    if nodes.is_empty() {
        return Err(AppError::NoSupportedConfig);
    }
    Ok(nodes)
}

fn napsternet_error(error: NapsternetError) -> AppError {
    match error {
        NapsternetError::PasswordRequired { creator_message } => {
            let mut message = "this file is password-protected; a password is required".to_string();
            if let Some(creator_message) = creator_message {
                message.push_str(&format!("\nCreator message: {creator_message}"));
            }
            AppError::InvalidArgument(message)
        }
        other => AppError::InvalidArgument(other.to_string()),
    }
}

fn parse_plain_nodes(input_data: &[u8]) -> crate::app::Result<Vec<Node>> {
    let config_text = decode_or_raw_text(input_data)?;
    reject_raw_json_config(&config_text)?;
    Ok(parse_text(&config_text))
}

pub async fn persist_nodes(
    database: &Database,
    mut source: ImportSource,
    nodes: &[Node],
    name: Option<&str>,
    headers: Option<&std::collections::BTreeMap<String, String>>,
) -> crate::app::Result<ImportSummary> {
    if let Some(name) = name {
        source.name = Some(name.to_string());
    }
    let summary = database
        .import_nodes_with_headers(&source, nodes, headers)
        .await?;
    if let Some(name) = name {
        database
            .set_subscription_name(summary.subscription_id, name)
            .await?;
    }
    Ok(summary)
}

pub fn load_single_node(input: &str) -> crate::app::Result<(ImportSource, Node)> {
    load_single_node_with_password(input, None)
}

pub fn load_single_node_with_password(
    input: &str,
    password: Option<&str>,
) -> crate::app::Result<(ImportSource, Node)> {
    let path = std::path::Path::new(input);
    if path.is_file() {
        let (source, bytes) = read_input(input)?;
        let nodes = parse_nodes_with_options(&bytes, source.name.as_deref(), password)?;
        return single_node_from_source(source, nodes);
    }
    if napsternet::looks_like_napsternet(input.as_bytes(), None) {
        let nodes = parse_nodes_with_options(input.as_bytes(), None, password)?;
        return single_node_from_source(
            ImportSource {
                kind: SourceKind::RawText,
                value: input.to_string(),
                name: None,
            },
            nodes,
        );
    }
    reject_raw_json_config(input)?;

    let mut nodes = parse_text(input).into_iter();
    let Some(node) = nodes.next() else {
        return Err(AppError::NoSupportedConfig);
    };

    if nodes.next().is_some() {
        return Err(AppError::MultipleConfigsForAdd);
    }

    Ok((
        ImportSource {
            kind: SourceKind::RawText,
            value: input.to_string(),
            name: node.name.clone(),
        },
        node,
    ))
}

fn single_node_from_source(
    source: ImportSource,
    mut nodes: Vec<Node>,
) -> crate::app::Result<(ImportSource, Node)> {
    let Some(node) = nodes.pop() else {
        return Err(AppError::NoSupportedConfig);
    };
    if !nodes.is_empty() {
        return Err(AppError::MultipleConfigsForAdd);
    }
    Ok((source, node))
}

fn reject_raw_json_config(config_text: &str) -> crate::app::Result<()> {
    if serde_json::from_str::<serde_json::Value>(config_text).is_ok() {
        return Err(AppError::RawJsonImportUnsupported);
    }

    Ok(())
}

pub async fn load_url_list(path: &str) -> crate::app::Result<(ImportSource, Vec<Node>)> {
    load_url_list_with_password(path, None).await
}

pub async fn load_url_list_with_password(
    path: &str,
    password: Option<&str>,
) -> crate::app::Result<(ImportSource, Vec<Node>)> {
    let (source, parts) =
        load_url_list_parts(path, |body| parse_nodes_with_options(body, None, password)).await?;
    Ok((source, parts.into_iter().flatten().collect()))
}

pub(crate) async fn load_url_list_parts<T>(
    path: &str,
    mut parse: impl FnMut(&[u8]) -> crate::app::Result<T>,
) -> crate::app::Result<(ImportSource, Vec<T>)> {
    crate::app::input::source::ensure_acquisition_allowed()?;
    if !std::path::Path::new(path).is_file() {
        return Err(AppError::InvalidArgument(
            "--url-list requires a local file of subscription URLs".into(),
        ));
    }
    let (source, bytes) = read_input_async(path).await?;
    let text = decode_or_raw_text(&bytes)?;
    let urls: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    if urls.iter().any(|url| !looks_like_url(url)) {
        return Err(AppError::InvalidArgument(
            "--url-list accepts only HTTP(S) subscription URLs".into(),
        ));
    }
    let mut parts = Vec::new();
    for url in urls {
        let (_, body) = read_input_async(url).await?;
        parts.push(parse(&body)?);
    }
    Ok((source, parts))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod subscription_tests;
