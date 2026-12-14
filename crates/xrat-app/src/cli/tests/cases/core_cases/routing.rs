use clap::Parser;

use crate::cli::{Cli, Command, ListFormat, RoutingArgs, RoutingCommand};

#[test]
fn parses_routing_list_defaults() {
    let cli = Cli::parse_from(["xrat", "routing", "list"]);
    match cli.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::List(args),
        }) => {
            assert_eq!(args.format, ListFormat::Table);
        }
        _ => panic!("expected routing list command"),
    }
}

#[test]
fn parses_routing_list_json() {
    let cli = Cli::parse_from(["xrat", "routing", "list", "--format", "json"]);
    match cli.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::List(args),
        }) => {
            assert_eq!(args.format, ListFormat::Json);
        }
        _ => panic!("expected routing list command"),
    }
}

#[test]
fn parses_routing_import() {
    let cli = Cli::parse_from([
        "xrat",
        "routing",
        "import",
        "happ://routing/add/test",
        "--name",
        "Custom Profile",
        "--use",
        "--replace",
        "--format",
        "tsv",
    ]);
    match cli.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::Import(args),
        }) => {
            assert_eq!(args.input, "happ://routing/add/test");
            assert_eq!(args.name.as_deref(), Some("Custom Profile"));
            assert!(args.r#use);
            assert!(args.replace);
            assert_eq!(args.format, ListFormat::Tsv);
        }
        _ => panic!("expected routing import command"),
    }
}

#[test]
fn parses_routing_use() {
    let cli = Cli::parse_from(["xrat", "routing", "use", "Custom Profile"]);
    match cli.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::Use(args),
        }) => {
            assert_eq!(args.target, "Custom Profile");
        }
        _ => panic!("expected routing use command"),
    }
}

#[test]
fn parses_routing_clear() {
    let cli = Cli::parse_from(["xrat", "routing", "clear"]);
    assert!(matches!(
        cli.command,
        Command::Routing(RoutingArgs {
            command: RoutingCommand::Clear
        })
    ));
}

#[test]
fn parses_routing_show() {
    let cli = Cli::parse_from([
        "xrat",
        "routing",
        "show",
        "Direct Russia",
        "--format",
        "json",
    ]);
    match cli.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::Show(args),
        }) => {
            assert_eq!(args.target.as_deref(), Some("Direct Russia"));
            assert_eq!(args.format, ListFormat::Json);
        }
        _ => panic!("expected routing show command"),
    }
}

#[test]
fn parses_routing_delete() {
    let cli = Cli::parse_from(["xrat", "routing", "delete", "Direct Russia", "--force"]);
    match cli.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::Delete(args),
        }) => {
            assert_eq!(args.target, "Direct Russia");
            assert!(args.force);
        }
        _ => panic!("expected routing delete command"),
    }
}

#[test]
fn parses_routing_export() {
    let cli = Cli::parse_from(["xrat", "routing", "export", "Custom Profile", "--on-add"]);
    match cli.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::Export(args),
        }) => {
            assert_eq!(args.target.as_deref(), Some("Custom Profile"));
            assert!(args.on_add);
        }
        _ => panic!("expected routing export command"),
    }

    let cli_alias = Cli::parse_from(["xrat", "routing", "export", "Custom Profile", "--onadd"]);
    match cli_alias.command {
        Command::Routing(RoutingArgs {
            command: RoutingCommand::Export(args),
        }) => {
            assert!(args.on_add);
        }
        _ => panic!("expected routing export command"),
    }
}
