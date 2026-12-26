//! Tests of the English `meshtown --help` text and the subcommand help texts (see `cli.rs`, `commands/run/args.rs`).

use clap::error::ErrorKind;

use super::{after_help_text, root_help};
use crate::cli::args::Cli;

const ABOUT: &str = "Reach the services on your devices from anywhere, through a private group of computers. Mesh Town needs no port forwarding, no central server and no accounts.";

fn top() -> String {
    Cli::command().render_help().to_string()
}

fn top_long() -> String {
    Cli::command().render_long_help().to_string()
}

/// Subcommand help as the program prints it: through the `DisplayHelp` error.
fn sub_help(name: &str) -> String {
    let err = Cli::command()
        .try_get_matches_from(["meshtown", name, "--help"])
        .expect_err("--help ends parsing");
    assert_eq!(err.kind(), ErrorKind::DisplayHelp);
    err.render().to_string()
}

fn sub_names() -> Vec<&'static str> {
    let mut v = vec!["run", "town", "config", "password", "access"];
    if cfg!(feature = "gui") {
        v.push("tray");
    }
    v
}

#[test]
fn top_help_speaks_english() {
    for help in [top(), top_long()] {
        for want in [
            ABOUT,
            "Usage: meshtown [COMMAND]",
            "Start:",
            "Global options:",
            "Run Mesh Town in this window, without an icon",
            "Manage the towns of this computer: list, create, show a key, inspect a key, delete",
            "Show and change the settings",
            "Remove the Mesh Town page password",
            "Show or change who can reach the Mesh Town page and proxy",
            "Show help. For help on one command, run: meshtown run --help",
            "Show version",
        ] {
            assert!(help.contains(want), "no \"{want}\" in the help:\n{help}");
        }
    }
    #[cfg(feature = "gui")]
    assert!(top().contains("Start Mesh Town with its icon next to the clock"));
}

#[test]
fn after_help_text_tells_how_to_create_a_town() {
    for has_tray in [true, false] {
        let text = after_help_text(has_tray);
        assert!(text.contains("meshtown town create <name>"), "{text}");
        assert!(text.contains("meshtown join"), "{text}");
    }
}

#[test]
fn top_help_has_no_clap_defaults() {
    for help in [top(), top_long()] {
        for bad in [
            "Print help",
            "Print version",
            "[env:",
            "<COMMAND>",
            "  help ",
        ] {
            assert!(!help.contains(bad), "\"{bad}\" in the help:\n{help}");
        }
    }
}

#[test]
fn top_help_headings_appear_once() {
    for help in [top(), top_long()] {
        for heading in ["Usage:", "Start:", "Global options:"] {
            assert_eq!(
                help.matches(heading).count(),
                1,
                "\"{heading}\" must appear once in the help:\n{help}"
            );
        }
    }
}

#[test]
fn groups_in_order() {
    let help = top();
    let names = vec![
        "  run ",
        "  join ",
        "  status ",
        "  stop ",
        "  invite ",
        "  town ",
        "  open ",
        "  password ",
        "  access ",
        "  config ",
    ];
    let pos: Vec<usize> = names
        .iter()
        .map(|n| {
            help.find(n)
                .unwrap_or_else(|| panic!("no \"{n}\":\n{help}"))
        })
        .collect();
    assert!(
        pos.windows(2).all(|w| w[0] < w[1]),
        "command order is broken:\n{help}"
    );
}

#[cfg(feature = "gui")]
#[test]
fn footer_names_default() {
    let help = top();
    assert!(
        help.contains("With no command, Mesh Town starts and shows its icon next to the clock."),
        "{help}"
    );
    assert!(
        help.contains("To join a town, use an invite from a member:"),
        "{help}"
    );
    assert!(help.contains("meshtown join \"<invite>\""), "{help}");
}

#[cfg(not(feature = "gui"))]
#[test]
fn footer_names_default() {
    let help = top();
    assert!(
        help.contains("Run `meshtown run` to start the node"),
        "{help}"
    );
    assert!(!help.contains("  tray "), "{help}");
    assert!(help.contains("meshtown join \"<invite>\""), "{help}");
}

#[test]
fn sub_help_speaks_english() {
    for name in sub_names() {
        let help = sub_help(name);
        assert!(
            help.contains(&format!("Usage: meshtown {name}")),
            "{name}:\n{help}"
        );
        for heading in ["Usage:", "Options:"] {
            assert_eq!(
                help.matches(heading).count(),
                1,
                "{name}: \"{heading}\":\n{help}"
            );
        }
        for bad in ["Arguments:", "Print help"] {
            assert!(!help.contains(bad), "{name}: \"{bad}\":\n{help}");
        }
    }
}

/// Value names allowed in the help: from the dictionary (`<KEY>`, `<SECONDS>`…).
const LABELS: [&str; 11] = [
    "PATH=VALUE",
    "TEXT",
    "KEY",
    "PATH",
    "SECONDS",
    "SITE",
    "ADDR:PORT",
    "PORT",
    "MODE",
    "TOWN",
    "INVITE_OR_KEY",
];

/// Labels in angle brackets in the text that are not among the allowed value names.
fn unknown_labels(s: &str) -> Vec<&str> {
    s.split('<')
        .skip(1)
        .filter_map(|tail| tail.split_once('>').map(|(label, _)| label))
        .filter(|label| !LABELS.contains(label))
        .collect()
}

#[test]
fn run_help_words() {
    let help = sub_help("run");
    for want in [
        "Add a site to your list, for example example.com. Mesh Town checks the site at startup. You can use this option more than once",
        "You can also set it with the MESHTOWN_KEY variable",
        "Or use the MESHTOWN_INVITE variable",
        "Or use the MESHTOWN_CONFIG variable",
        "--set <PATH=VALUE>",
        "Quote text that looks like JSON",
        "--site <SITE>",
    ] {
        assert!(help.contains(want), "no \"{want}\":\n{help}");
    }
    assert!(
        help.find("--invite").expect("--invite") < help.find("--key").expect("--key"),
        "{help}"
    );
    assert!(!help.contains("[env:"), "{help}");
    for gone in [
        "--probe-interval",
        "--save-config",
        "--domain",
        "--no-checks",
    ] {
        assert!(!help.contains(gone), "{gone}:\n{help}");
    }
    assert!(
        !help.contains("--relay-only") && !help.contains("--no-relay"),
        "{help}"
    );
    assert_eq!(unknown_labels(&help), Vec::<&str>::new(), "{help}");
    // The flag names are `--set`, `--config`; the descriptions say "site" and "settings file".
    let prose: Vec<String> = help
        .lines()
        .filter_map(|l| l.trim_start().split_once("  ").map(|(_, d)| d))
        .map(|d| d.replace("config.json", "").replace("`config path`", ""))
        .collect();
    for bad in ["domain", "config"] {
        assert!(prose.iter().all(|d| !d.contains(bad)), "\"{bad}\":\n{help}");
    }
}

#[test]
fn help_flags_still_display() {
    for args in [
        vec!["-h"],
        vec!["--help"],
        vec!["run", "--help"],
        vec!["run", "-h"],
    ] {
        let argv: Vec<&str> = std::iter::once("meshtown")
            .chain(args.iter().copied())
            .collect();
        let err = Cli::command()
            .try_get_matches_from(&argv)
            .expect_err("help");
        assert_eq!(err.kind(), ErrorKind::DisplayHelp, "{argv:?}");
    }
    for flag in ["-V", "--version"] {
        let err = Cli::command()
            .try_get_matches_from(["meshtown", flag])
            .expect_err("version");
        assert_eq!(err.kind(), ErrorKind::DisplayVersion, "{flag}");
    }
}

#[test]
fn help_word_is_not_a_command() {
    let err = Cli::command()
        .try_get_matches_from(["meshtown", "help"])
        .expect_err("help is not a command");
    assert_eq!(err.kind(), ErrorKind::InvalidSubcommand);
}

#[test]
fn env_hidden_but_read() {
    let cmd = Cli::command();
    let run = cmd.find_subcommand("run").expect("run");
    for (id, var) in [("key", "MESHTOWN_KEY"), ("invite", "MESHTOWN_INVITE")] {
        let arg = run.get_arguments().find(|a| a.get_id() == id).expect(id);
        assert_eq!(arg.get_env().and_then(|e| e.to_str()), Some(var), "{id}");
        assert!(
            arg.is_hide_env_set(),
            "{id}: the variable is not hidden in the help"
        );
    }
}

fn small(names: &[&'static str]) -> clap::Command {
    names.iter().fold(
        clap::Command::new("meshtown").about("About text"),
        |cmd, n| cmd.subcommand(clap::Command::new(*n).about("Does a thing")),
    )
}

#[test]
fn name_missing_from_command_is_not_printed() {
    let help = root_help(&small(&["run", "status"]), false);
    assert!(help.contains("Start:\n  run "), "{help}");
    assert!(!help.contains("  town "), "{help}");
    assert!(!help.contains("Network:"), "{help}");
    assert!(!help.contains("  join "), "{help}");
}

#[test]
fn command_missing_from_table_goes_to_other() {
    let help = root_help(&small(&["run", "bogus"]), false);
    let other = help
        .find("Other:\n  bogus ")
        .unwrap_or_else(|| panic!("{help}"));
    assert!(help.find("Start:").expect("Start") < other, "{help}");
}

#[test]
fn root_help_lists_global_options() {
    let help = top();
    let block = help
        .split("Global options:")
        .nth(1)
        .unwrap_or_else(|| panic!("{help}"));
    for flag in [
        "--config <PATH>",
        "--web-port <PORT>",
        "--town <TOWN>",
        "--json",
        "--yes",
        "-h, --help",
        "-V, --version",
    ] {
        assert!(block.contains(flag), "no {flag}:\n{help}");
    }
}

/// The help of a nested command as the program prints it.
fn nested_help(path: &[&str]) -> String {
    let mut args = vec!["meshtown"];
    args.extend_from_slice(path);
    args.push("--help");
    let err = Cli::command()
        .try_get_matches_from(args)
        .expect_err("--help ends parsing");
    err.render().to_string()
}

#[test]
fn member_help_hides_refused_globals() {
    for action in [
        "list",
        "log",
        "admit",
        "exclude",
        "unexclude",
        "block",
        "unblock",
        "admin",
    ] {
        let help = nested_help(&["member", action]);
        assert!(!help.contains("--yes"), "member {action}:\n{help}");
        assert!(help.contains("--town"), "member {action}:\n{help}");
    }
    assert!(!sub_help("status").contains("--yes"));
}

#[test]
fn help_keeps_yes_where_it_is_taken() {
    assert!(sub_help("leave").contains("--yes"));
    assert!(nested_help(&["town", "delete"]).contains("--yes"));
}

#[test]
fn help_hides_old_names() {
    for help in [top(), sub_help("town")] {
        assert!(!help.contains("--net"), "{help}");
        assert!(!help.contains("  network "), "{help}");
    }
    // the old names still parse
    let parsed = Cli::command().try_get_matches_from(["meshtown", "network", "list", "--net", "x"]);
    assert!(parsed.is_ok(), "{parsed:?}");
}
