use super::*;
use crate::cli::args::Cli;
use std::collections::BTreeMap;
use std::path::Path;

fn nested_help(path: &[&str]) -> String {
    let mut args = vec!["meshtown"];
    args.extend_from_slice(path);
    args.push("--help");
    let err = Cli::command()
        .try_get_matches_from(args)
        .expect_err("--help ends parsing");
    err.render().to_string()
}

fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("read dir").flatten() {
        let path = entry.path();
        let name = path.to_string_lossy().to_string();
        match (
            path.is_dir(),
            name.ends_with(".rs") && !name.ends_with("_tests.rs"),
        ) {
            (true, _) => sources(&path, out),
            (false, true) => out.push(std::fs::read_to_string(&path).expect("read file")),
            (false, false) => {}
        }
    }
}

/// The `g.allow("<command>", &[...])` calls of the handlers: the command and the options of all its calls.
fn allowed_in_handlers() -> BTreeMap<String, Vec<&'static str>> {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("cli"),
        &mut files,
    );
    let mut found: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
    for text in files {
        for call in text.split("g.allow(\"").skip(1) {
            let (command, rest) = call.split_once('"').expect("command name");
            let list = rest.split_once("&[").expect("list").1;
            let list = list.split_once(']').expect("end of list").0;
            let entry = found.entry(command.to_string()).or_default();
            for (word, id) in [
                ("Global::Net", "net"),
                ("Global::Json", "json"),
                ("Global::Yes", "yes"),
            ] {
                if list.contains(word) && !entry.contains(&id) {
                    entry.push(id);
                }
            }
        }
    }
    found
}

#[test]
fn table_matches_the_allow_calls_of_the_handlers() {
    let found = allowed_in_handlers();
    assert!(found.len() > 15, "{found:?}");
    for (command, ids) in found {
        let path: Vec<String> = command.split(' ').map(String::from).collect();
        let mut table: Vec<&str> = takes(&path).iter().map(|g| g.id()).collect();
        let mut ids = ids;
        table.sort_unstable();
        ids.sort_unstable();
        assert_eq!(table, ids, "`{command}`: the table and the handler differ");
    }
}

#[test]
fn help_lists_only_the_options_a_command_takes() {
    let cases: [(&[&str], &[&str], &[&str]); 7] = [
        (&["stop"], &[], &["--net", "--json", "--yes"]),
        (&["run"], &[], &["--net", "--json", "--yes"]),
        (&["join"], &[], &["--net", "--json", "--yes"]),
        (&["access", "proxy"], &[], &["--net", "--json", "--yes"]),
        (&["network", "list"], &["--json"], &["--net", "--yes"]),
        (&["network", "delete"], &["--net", "--yes"], &["--json"]),
        (&["invite"], &["--net", "--json"], &["--yes"]),
    ];
    for (path, shown, hidden) in cases {
        let help = nested_help(path);
        for flag in shown {
            assert!(help.contains(flag), "{path:?} lacks {flag}:\n{help}");
        }
        for flag in hidden {
            assert!(!help.contains(flag), "{path:?} lists {flag}:\n{help}");
        }
    }
}

#[test]
fn hiding_keeps_the_options_parsable() {
    for args in [
        vec!["meshtown", "network", "list", "--json"],
        vec!["meshtown", "network", "delete", "--yes", "--net", "x"],
        vec!["meshtown", "member", "list", "--net", "x", "--json"],
        vec!["meshtown", "leave", "--yes", "--json", "--net", "x"],
    ] {
        let parsed = Cli::command().try_get_matches_from(args.clone());
        assert!(parsed.is_ok(), "{args:?}: {parsed:?}");
    }
}
