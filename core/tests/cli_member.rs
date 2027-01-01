//! The `member` group of the real binary: the list and the refusals of a running node, and the command
//! line errors that need no node.

#[path = "common/cli_node.rs"]
mod cli_node;

use std::process::Output;
use std::time::{Duration, Instant};

use cli_node::{cli_in as mesh, free_port, private_dir, stderr as err, stdout as out, CliNode};

fn code(o: &Output) -> Option<i32> {
    o.status.code()
}

mod without_a_node {
    use super::*;

    fn run(tag: &str, args: &[&str]) -> Output {
        let dir = private_dir(tag);
        let o = mesh(args, &dir, free_port());
        let _ = std::fs::remove_dir_all(&dir);
        o
    }

    #[test]
    fn no_node_is_three() {
        let o = run("mem-nonode", &["member", "list"]);
        assert_eq!(code(&o), Some(3), "stderr: {}", err(&o));
    }

    #[test]
    fn bad_reason_is_usage_before_connect() {
        let long = "x".repeat(81);
        let o = run(
            "mem-reason",
            &["member", "exclude", "laptop", "--reason", &long],
        );
        assert_eq!(code(&o), Some(2), "stderr: {}", err(&o));
        assert!(err(&o).contains("--reason"), "{}", err(&o));
    }

    #[test]
    fn yes_flag_is_usage() {
        let o = run("mem-yes", &["member", "list", "--yes"]);
        assert_eq!(code(&o), Some(2), "stderr: {}", err(&o));
        assert!(err(&o).contains("--yes"), "{}", err(&o));
    }

    #[test]
    fn missing_member_arg_is_usage() {
        let o = run("mem-noarg", &["member", "admit"]);
        assert_eq!(code(&o), Some(2), "stderr: {}", err(&o));
    }

    #[test]
    fn member_help_lists_all_verbs() {
        let o = run("mem-help", &["member", "--help"]);
        assert_eq!(code(&o), Some(0), "stderr: {}", err(&o));
        let text = out(&o);
        for verb in [
            "list",
            "admit",
            "exclude",
            "unexclude",
            "block",
            "unblock",
            "admin",
        ] {
            assert!(text.contains(verb), "{verb} missing in {text}");
        }
    }
}

mod with_a_node {
    use super::*;

    /// Runs a command again while the node answers that it is starting: creating a network restarts it.
    fn settled(node: &CliNode, args: &[&str]) -> Output {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let o = node.cli(args);
            let waiting = err(&o).contains("is starting") || err(&o).contains("no town");
            if !waiting || Instant::now() > deadline {
                return o;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn node_with_network() -> CliNode {
        let node = CliNode::start(&[]);
        let made = node.cli(&["town", "create", "ourgame"]);
        assert_eq!(code(&made), Some(0), "stderr: {}", err(&made));
        node
    }

    fn own_id(node: &CliNode) -> String {
        let listed = settled(node, &["member", "list"]);
        let text = out(&listed);
        let row = text
            .lines()
            .nth(1)
            .unwrap_or_else(|| panic!("no row: {text}"));
        row.split_whitespace().next().expect("id").to_string()
    }

    #[test]
    fn list_shows_self_row() {
        let node = node_with_network();
        let o = settled(&node, &["member", "list"]);
        assert_eq!(code(&o), Some(0), "stderr: {}", err(&o));
        let text = out(&o);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        assert!(lines[0].starts_with("ID"), "{text}");
        assert!(lines[1].contains("(this computer)"), "{text}");
        let json = settled(&node, &["member", "list", "--json"]);
        assert!(out(&json).contains("\"members\""), "{}", out(&json));
    }

    #[test]
    fn admit_self_refused() {
        let node = node_with_network();
        let id = own_id(&node);
        let o = settled(&node, &["member", "admit", &id]);
        assert_eq!(code(&o), Some(1), "stderr: {}", err(&o));
        assert!(err(&o).contains("your own computer"), "{}", err(&o));
    }

    /// The creator of a network keeps the role, so the node refuses to take it away.
    #[test]
    fn revoke_creator_refused() {
        let node = node_with_network();
        let id = own_id(&node);
        let o = settled(&node, &["member", "admin", &id, "--revoke"]);
        assert_eq!(code(&o), Some(1), "stderr: {}", err(&o));
        assert!(err(&o).contains("the creator of this town"), "{}", err(&o));
        assert!(err(&o).contains("member list"), "{}", err(&o));
    }

    /// The own row carries the name the node runs under, so the name works as a member reference.
    #[test]
    fn own_name_resolves_to_self() {
        let node = CliNode::start(&["--set", "node.name=alpha"]);
        let made = node.cli(&["town", "create", "ourgame"]);
        assert_eq!(code(&made), Some(0), "stderr: {}", err(&made));
        let o = settled(&node, &["member", "admit", "alpha"]);
        assert_eq!(code(&o), Some(1), "stderr: {}", err(&o));
        assert!(err(&o).contains("your own computer"), "{}", err(&o));
        let listed = settled(&node, &["member", "list"]);
        assert!(
            out(&listed).contains("alpha (this computer)"),
            "{}",
            out(&listed)
        );
    }

    #[test]
    fn unknown_net_lists_nets() {
        let node = node_with_network();
        let o = settled(&node, &["member", "list", "--town", "nope"]);
        assert_eq!(code(&o), Some(1), "stderr: {}", err(&o));
        assert!(err(&o).contains("no town matches"), "{}", err(&o));
    }
}

/// `member log` against a page that answers by a script: what the command prints and how it ends.
mod log {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::cli_node::spawn_cli;
    use super::*;

    const END: &str = "== End of report ==\n";

    fn reply(status: &str, body: &str) -> String {
        format!("HTTP/1.0 {status}\r\nContent-Type: text/plain\r\n\r\n{body}")
    }

    fn member_list() -> String {
        let id = "ab".repeat(32);
        let body =
            format!(r#"{{"members":[{{"id":"abababab","id_full":"{id}","name":"phone"}}]}}"#);
        reply("200 OK", &body)
    }

    const TWO_TOWNS: &str = r#"{"nets":[{"id":"main","label":"Home"},{"id":"n2","label":"Work"}]}"#;

    /// A page with one member, `phone`; it answers `log` for the log after `wait`.
    fn page(log: String, wait: Duration) -> u16 {
        page_of(r#"{"nets":[]}"#, "/api/members/log?id=abab", log, wait)
    }

    /// The same page with the towns `nets`; the log is at `log_path` only.
    fn page_of(nets: &'static str, log_path: &'static str, log: String, wait: Duration) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("port");
        let port = listener.local_addr().expect("address").port();
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let mut conn = conn.expect("a connection");
                let mut request = [0u8; 2048];
                let n = conn.read(&mut request).expect("a request");
                let request = String::from_utf8_lossy(&request[..n]).into_owned();
                let answer = if request.contains("/api/nets") {
                    reply("200 OK", nets)
                } else if request.contains(log_path) {
                    std::thread::sleep(wait);
                    log.clone()
                } else if request.contains("/members/log") {
                    reply("404 Not Found", "")
                } else {
                    member_list()
                };
                // The command can leave before the whole answer is written.
                let _ = conn.write_all(answer.as_bytes());
            }
        });
        port
    }

    fn run(log: String, wait: Duration) -> Output {
        let dir = private_dir("mem-log");
        let o = mesh(&["member", "log", "phone"], &dir, page(log, wait));
        let _ = std::fs::remove_dir_all(&dir);
        o
    }

    #[test]
    fn log_without_a_node_is_three() {
        let dir = private_dir("mem-log-nonode");
        let o = mesh(&["member", "log", "phone"], &dir, free_port());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code(&o), Some(3), "stderr: {}", err(&o));
    }

    #[test]
    fn log_with_json_is_usage() {
        let dir = private_dir("mem-log-json");
        let o = mesh(&["member", "log", "phone", "--json"], &dir, free_port());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code(&o), Some(2), "stderr: {}", err(&o));
        assert!(err(&o).contains("--json"), "{}", err(&o));
    }

    #[test]
    fn log_of_an_offline_member_tells_what_to_do() {
        let body = r#"{"error":"member_offline","message":"This member is not online"}"#;
        let o = run(reply("409 Conflict", body), Duration::ZERO);
        assert_eq!(code(&o), Some(1), "stderr: {}", err(&o));
        let text = "This member is not online. Turn on Mesh Town on that device, then try again.";
        assert!(err(&o).contains(text), "{}", err(&o));
        assert_eq!(out(&o), "");
    }

    #[test]
    fn each_log_refusal_has_its_advice() {
        let cases = [
            (
                "log_closed",
                "On that device, open About and turn on \"Let members read this log\". Then choose your computer.",
            ),
            (
                "denied_by_me",
                "Run `meshtown member list` to see the status of the member.",
            ),
            (
                "denied_by_member",
                "Run `meshtown member list` to see if this computer is still in the town.",
            ),
            ("log_busy", "Try again in a minute."),
            ("log_unsupported", "Update Mesh Town on that device."),
        ];
        for (name, advice) in cases {
            let body = format!(r#"{{"error":"{name}","message":"why"}}"#);
            let o = run(reply("409 Conflict", &body), Duration::ZERO);
            assert!(err(&o).contains(&format!("why. {advice}")), "{}", err(&o));
        }
    }

    #[test]
    fn a_whole_log_is_printed() {
        let text = format!("one\n\x1b[2Jtwo\n{END}");
        // The node can take longer than one plain request to reach a member.
        let o = run(reply("200 OK", &text), Duration::from_secs(6));
        assert_eq!(code(&o), Some(0), "stderr: {}", err(&o));
        assert_eq!(out(&o), format!("one\n[2Jtwo\n{END}"));
    }

    #[test]
    fn log_with_a_town_asks_that_town() {
        let dir = private_dir("mem-log-town");
        let text = format!("one\n{END}");
        let path = "/api/net/n2/members/log?id=abab";
        let port = page_of(TWO_TOWNS, path, reply("200 OK", &text), Duration::ZERO);
        let o = mesh(&["member", "log", "phone", "--town", "n2"], &dir, port);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code(&o), Some(0), "stderr: {}", err(&o));
        assert_eq!(out(&o), text);
    }

    #[test]
    fn a_cut_log_is_one() {
        let o = run(reply("200 OK", "one\ntwo"), Duration::ZERO);
        assert_eq!(code(&o), Some(1), "stderr: {}", err(&o));
        assert_eq!(out(&o), "one\ntwo");
        let text = "The log is not complete: the connection closed before the end.";
        assert!(err(&o).contains(text), "{}", err(&o));
    }

    #[test]
    fn a_reader_that_leaves_ends_the_command_quietly() {
        let dir = private_dir("mem-log-pipe");
        let text = format!("{}{END}", "line of the log\n".repeat(100_000));
        let port = page(reply("200 OK", &text), Duration::ZERO);
        let mut child = spawn_cli(&["member", "log", "phone"], &dir, port);
        drop(child.stdout.take());
        let o = child.wait_with_output().expect("the command ends");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(code(&o), Some(0), "stderr: {}", err(&o));
        assert_eq!(err(&o), "");
    }
}

/// `member exclude` against a page that answers by a script: the removal goes through and one invite is open.
mod exclude {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    fn page() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("port");
        let port = listener.local_addr().expect("address").port();
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let mut conn = conn.expect("a connection");
                let mut request = [0u8; 2048];
                let n = conn.read(&mut request).expect("a request");
                let body = answer(&String::from_utf8_lossy(&request[..n]));
                let _ = write!(
                    conn,
                    "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{body}"
                );
            }
        });
        port
    }

    fn answer(request: &str) -> String {
        if request.contains("/api/nets") {
            r#"{"nets":[]}"#.to_string()
        } else if request.contains("/api/members/exclude") {
            r#"{"changed":true}"#.to_string()
        } else if request.contains("/api/network/invites") {
            r#"{"invites":[{"for_whom":"Anna"}]}"#.to_string()
        } else {
            let id = "ab".repeat(32);
            format!(r#"{{"members":[{{"id":"abababab","id_full":"{id}","name":"phone"}}]}}"#)
        }
    }

    fn run(tag: &str, args: &[&str]) -> Output {
        let dir = private_dir(tag);
        let o = mesh(args, &dir, page());
        let _ = std::fs::remove_dir_all(&dir);
        o
    }

    #[test]
    fn exclude_names_a_pending_invite() {
        let o = run("mem-invite", &["member", "exclude", "phone"]);
        assert_eq!(code(&o), Some(0), "stderr: {}", err(&o));
        let removed = "Removed phone (abababab) from the town.";
        let open = "One pending invite still works: \"Anna\". phone (abababab) can come back";
        assert!(
            err(&o).contains(&format!("{removed}\n{open}")),
            "{}",
            err(&o)
        );
    }

    #[test]
    fn exclude_with_json_says_nothing_about_invites() {
        let o = run("mem-invite-json", &["member", "exclude", "phone", "--json"]);
        assert_eq!(code(&o), Some(0), "stderr: {}", err(&o));
        assert_eq!(err(&o), "");
    }
}
