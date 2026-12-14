use std::fs;
use std::io::Read;

use crate::app::AppError;
use crate::cli::{ParseArgs, ParseEngine};
use xrat_config::{EngineMode, ParsedEntry, parse_links_batch};

use super::json_output::{print_details, print_json};

pub async fn run(args: &ParseArgs) -> crate::app::Result<()> {
    validate_inputs(args)?;
    let inputs = load_inputs(args)?;

    if inputs.is_empty() {
        return Err(AppError::NoSupportedConfig);
    }

    if inputs.len() == 1 && xrat_config::happ::is_happ_routing_link(&inputs[0].link) {
        return print_happ_routing(&inputs[0].link, args.json, args.engine);
    }

    if args.json && inputs.len() != 1 {
        return Err(AppError::InvalidArgument(
            "--json supports exactly one config link".to_string(),
        ));
    }

    let parsed = parse_inputs(&inputs, args.engine)?;

    for (index, entry) in parsed.iter().enumerate() {
        if args.json {
            print_json(&entry.node, entry.engine)?;
        } else {
            if inputs.len() > 1 {
                println!("Config #{}", index + 1);
            }
            print_details(&entry.node, entry.engine);
        }
    }

    Ok(())
}

pub(super) fn parse_inputs(
    inputs: &[ParseInput],
    requested_engine: ParseEngine,
) -> crate::app::Result<Vec<ParsedEntry>> {
    let batch_inputs: Vec<(String, String)> = inputs
        .iter()
        .map(|input| (input.source.clone(), input.link.clone()))
        .collect();
    let parsed = parse_links_batch(&batch_inputs, to_engine_mode(requested_engine))
        .map_err(|error| AppError::InvalidArgument(error.to_string()))?;

    if parsed.is_empty() {
        return Err(AppError::NoSupportedConfig);
    }

    Ok(parsed)
}

pub(super) fn validate_inputs(args: &ParseArgs) -> crate::app::Result<()> {
    let mut modes = 0u8;
    if args.input.is_some() {
        modes += 1;
    }
    if args.file.is_some() {
        modes += 1;
    }
    if args.stdin {
        modes += 1;
    }

    if modes == 0 {
        return Err(AppError::InvalidArgument(
            "provide one input: positional <input>, --file, or --stdin".to_string(),
        ));
    }
    if modes > 1 {
        return Err(AppError::InvalidArgument(
            "use only one input mode: positional <input>, --file, or --stdin".to_string(),
        ));
    }

    Ok(())
}

#[derive(Debug, Clone)]
pub(super) struct ParseInput {
    pub(super) link: String,
    pub(super) source: String,
}

fn load_inputs(args: &ParseArgs) -> crate::app::Result<Vec<ParseInput>> {
    if let Some(input) = &args.input {
        return Ok(vec![ParseInput {
            link: input.trim().to_string(),
            source: "arg".to_string(),
        }]);
    }

    if let Some(path) = &args.file {
        let raw_bytes = fs::read(path)?;
        let decoded = decode_input_text(&raw_bytes, &format!("file {}", path.to_string_lossy()))?;
        return Ok(extract_inputs(
            &decoded,
            &format!("file {}", path.to_string_lossy()),
        ));
    }

    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input)?;
    let decoded = decode_input_text(&input, "stdin")?;
    Ok(extract_inputs(&decoded, "stdin"))
}

pub(super) fn decode_input_text(raw: &[u8], source: &str) -> crate::app::Result<String> {
    xrat_support::decode::decode_or_raw_text(raw).map_err(|error| {
        AppError::InvalidArgument(format!("failed to decode {source} input: {error}"))
    })
}

pub(super) fn extract_inputs(input: &str, source_prefix: &str) -> Vec<ParseInput> {
    input
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(line_no, link)| ParseInput {
            link: link.to_string(),
            source: format!("{source_prefix} line {line_no}"),
        })
        .collect()
}

fn to_engine_mode(engine: ParseEngine) -> EngineMode {
    match engine {
        ParseEngine::Auto => EngineMode::Auto,
        ParseEngine::Xray => EngineMode::Xray,
        ParseEngine::SingBox => EngineMode::SingBox,
    }
}

fn print_happ_routing(
    link: &str,
    json_output: bool,
    engine: ParseEngine,
) -> crate::app::Result<()> {
    let (action, payload) = xrat_config::happ::parse_happ_routing_link(link)
        .map_err(|err| AppError::InvalidArgument(err.to_string()))?;

    if json_output {
        use crate::app::config::{RoutingProfile, RoutingSettings};
        use crate::app::services::runtime_tuning::{
            apply_xray_routing_options, build_singbox_routing_options,
        };
        let routing = RoutingSettings {
            active_profile: Some(payload.name.clone()),
            profiles: vec![RoutingProfile::from_happ_payload(&payload)],
            ..Default::default()
        };
        let dummy_node = xrat_model::Node {
            protocol: xrat_model::Protocol::Vless,
            address: "127.0.0.1".to_string(),
            port: 443,
            username: None,
            uuid: Some("00000000-0000-0000-0000-000000000000".to_string()),
            password: None,
            method: None,
            network: "tcp".to_string(),
            tls: None,
            sni: None,
            host: None,
            path: None,
            name: Some("test".to_string()),
            extensions: None,
            raw_config: String::new(),
        };

        let routing_json = match engine {
            ParseEngine::SingBox => {
                let options = build_singbox_routing_options(&routing)?;
                let config = xrat_engines::singbox::generate_singbox_runtime_config(
                    &dummy_node,
                    Vec::new(),
                    None,
                    Some(&options),
                )
                .map_err(AppError::InvalidArgument)?;
                serde_json::to_value(&config.route)?
            }
            ParseEngine::Auto | ParseEngine::Xray => {
                let mut options = xrat_engines::xray::XrayGenOptions::default();
                apply_xray_routing_options(&mut options, &routing)?;
                let config = xrat_engines::xray::generate_runtime_config_for_inbounds_with_options(
                    &dummy_node,
                    Some(("127.0.0.1", 1080, false)),
                    None,
                    &options,
                )
                .map_err(AppError::InvalidArgument)?;
                serde_json::to_value(&config.routing)?
            }
        };
        println!("{}", serde_json::to_string_pretty(&routing_json)?);
    } else {
        let color = crate::app::commands::output::color_enabled();
        println!(
            "{}",
            crate::app::commands::output::format_kv(
                Some(&format!("Routing Profile: {}", payload.name)),
                &[
                    ("Action", format!("{action:?}")),
                    ("Global Proxy", payload.global_proxy.to_string()),
                    (
                        "Route Order",
                        payload.route_order.as_deref().unwrap_or("-").to_string()
                    ),
                    (
                        "Domain Strategy",
                        payload
                            .domain_strategy
                            .as_deref()
                            .unwrap_or("-")
                            .to_string()
                    ),
                    (
                        "Direct Rules",
                        format!(
                            "{} sites, {} IPs",
                            payload.direct_sites.len(),
                            payload.direct_ip.len()
                        )
                    ),
                    (
                        "Block Rules",
                        format!(
                            "{} sites, {} IPs",
                            payload.block_sites.len(),
                            payload.block_ip.len()
                        )
                    ),
                    (
                        "Proxy Rules",
                        format!(
                            "{} sites, {} IPs",
                            payload.proxy_sites.len(),
                            payload.proxy_ip.len()
                        )
                    ),
                ],
                color,
            )
        );
    }

    Ok(())
}
