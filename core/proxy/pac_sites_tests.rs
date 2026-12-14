//! Tests of the PAC for the names a guest uses: the script sends them to the proxy and nowhere else.
//! There is no script engine in these tests. The text of the script is checked, and `proxied` reads the list
//! out of the check and searches it as the script does (`indexOf` is `str::find`).

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::*;
use crate::config::config_file::NetSlotId;
use crate::ports_sharing::sites::UsedSite;
use crate::proxy::front::NetDirectory;
use crate::transport::net::facade::test_support::pid;

const MESH: &str = "SOCKS5 a; PROXY a";
const ROUTE: &str = "SOCKS5 a; PROXY a; DIRECT";

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn script_for(names: &[&str]) -> String {
    pac_script(ROUTE, MESH, &strings(names))
}

/// The line of the check for used names, from `if` to its closing brace.
fn used_branch(script: &str) -> String {
    let from = position(script, "if (\" ");
    let tail = &script[from..];
    tail[..=tail.find('}').expect("the branch is closed")].to_string()
}

/// What the script does with `host`: `true` when the check for used names answers with the proxy. The host
/// is made lower case and loses its empty labels first, as the script does.
fn proxied(script: &str, host: &str) -> bool {
    let branch = used_branch(script);
    let list = branch.split('"').nth(1).expect("the list is a string");
    let h = host.to_lowercase();
    let labels: Vec<&str> = h.split('.').filter(|label| !label.is_empty()).collect();
    list.contains(&format!(" {} ", labels.join(".")))
}

#[test]
fn pac_sends_used_plain_and_local_names_to_proxy() {
    // given: a short name and a name under `.local`, both of which the local rules would send direct
    let script = script_for(&["stand", "x.local"]);

    // then: both go to the proxy
    assert!(proxied(&script, "stand"));
    assert!(proxied(&script, "x.local"));
    assert!(
        proxied(&script, "STAND."),
        "the case and the final dot do not matter"
    );
    assert!(used_branch(&script).contains(&format!("return \"{MESH}\";")));

    // and: the check stands before the local rules, the direct answer and the route of ordinary hosts
    let check = position(
        &script,
        "if (\" stand x.local \".indexOf(\" \" + used + \" \") >= 0)",
    );
    assert!(check < position(&script, "isLocalHost("), "{script}");
    assert!(check < position(&script, "return \"DIRECT\""), "{script}");
    assert!(
        check < position(&script, &format!("return \"{ROUTE}\"")),
        "{script}"
    );
}

/// The script has no engine here, so the test holds the line that drops the empty labels.
#[test]
fn pac_drops_empty_labels_before_the_check() {
    let script = script_for(&["stand", "x.local"]);

    let line = r#"var used = h.replace(/\.+/g, ".").replace(/^\./, "");"#;
    assert!(
        position(&script, line) < position(&script, "if (\" "),
        "{script}"
    );
    for host in ["x..local", ".x.local", ".stand", "stand.."] {
        assert!(proxied(&script, host), "{host}");
    }
}

#[test]
fn pac_used_name_has_no_direct_fallback() {
    // given: the route of ordinary hosts has the tail, as in a PAC that is not strict
    let script = script_for(&["stand"]);
    assert!(script.contains(&format!("return \"{ROUTE}\";")));

    // then: the answer for a used name is the proxy and no tail
    let branch = used_branch(&script);
    assert!(branch.contains(&format!("return \"{MESH}\";")), "{branch}");
    assert!(!branch.contains("DIRECT"), "{branch}");
}

#[test]
fn pac_does_not_match_a_part_of_a_name() {
    let script = script_for(&["stand"]);

    for other in ["stand2", "my.stand", "stan", "tand", "stand.example", ""] {
        assert!(!proxied(&script, other), "{other:?} is not the used name");
    }
}

#[test]
fn pac_name_constructor_is_ordinary() {
    // given: a script whose list holds other names
    let script = script_for(&["stand"]);

    // then: no name of an object matches, and the script has no object to look into
    for name in ["constructor", "__proto__", "tostring", "hasownproperty"] {
        assert!(!proxied(&script, name), "{name}");
    }
    let code = code_without_comments(&script);
    assert!(!code.contains("[h]") && !code.contains(" in "), "{code}");

    // and: a used name of this kind is only found when it is in the list
    assert!(proxied(&script_for(&["constructor"]), "constructor"));
}

#[test]
fn pac_without_sites_is_unchanged() {
    // given: the template without the lines of the check
    let template = PAC_TEMPLATE.replace(USED_BEGIN, "\u{1}");
    let (head, rest) = template.split_once('\u{1}').unwrap();
    let (_, tail) = rest.split_once(USED_END).unwrap();
    let old = format!("{head}{tail}")
        .replace("__MESH__", MESH)
        .replace("__ROUTE__", ROUTE);

    // then: no list, or no name that the script may hold, gives that text, byte for byte
    assert_eq!(script_for(&[]), old);
    assert!(!old.contains("indexOf(\" \"") && !old.contains("__USED"));
    let refused = [
        "localhost",
        "Stand",
        "stand.",
        "a b",
        "10.0.0.1",
        "x\"y",
        "",
        "q.meshtown",
    ];
    assert_eq!(script_for(&refused), old);
}

#[test]
fn pac_names_hold_only_stored_names() {
    let script = script_for(&["stand", "Stand", "a b", "ok-name1.example"]);

    assert!(script.contains("\" stand ok-name1.example \""), "{script}");
    assert!(script.is_ascii());
    assert!(!script.contains("__USED"));
}

fn used(name: &str) -> UsedSite {
    UsedSite {
        name: name.to_string(),
        node: pid(2),
    }
}

#[test]
fn pac_lists_stopped_network_names() {
    // given: two networks with lists and no running network at all, and a name in both
    let (nets, other) = (
        NetDirectory::default(),
        NetSlotId::parse("abcdef").expect("a slot"),
    );
    nets.set_used_sites(&NetSlotId::main(), &[used("stand"), used("b.local")]);
    nets.set_used_sites(&other, &[used("a.example"), used("stand")]);

    // then: the names are ascending and appear once
    assert_eq!(
        nets.used_names(),
        strings(&["a.example", "b.local", "stand"])
    );
    let script = pac_script(ROUTE, MESH, &nets.used_names());
    assert!(script.contains("\" a.example b.local stand \""), "{script}");

    // and: a network that leaves takes its names along
    nets.leave_used_sites(&other);
    assert_eq!(nets.used_names(), strings(&["b.local", "stand"]));
}

/// One request to the proxy port of a guest that has no network; returns the whole answer.
async fn ask_without_network(nets: NetDirectory, method: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (mut client, accepted) = (client.unwrap(), accepted.unwrap().0);
    let from = client.local_addr().unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    crate::node::output::spawn(crate::proxy::serve::dispatch(
        accepted, None, nets, from, deadline,
    ));
    let request = format!("{method} /proxy.pac HTTP/1.1\r\nHost: {addr}\r\n\r\n");
    client.write_all(request.as_bytes()).await.unwrap();
    let mut answer = Vec::new();
    let read = client.read_to_end(&mut answer);
    tokio::time::timeout(Duration::from_secs(10), read)
        .await
        .unwrap()
        .unwrap();
    String::from_utf8(answer).unwrap()
}

#[tokio::test]
async fn pac_has_nosniff() {
    let nets = NetDirectory::default();
    nets.set_used_sites(&NetSlotId::main(), &[used("stand")]);

    for method in ["GET", "HEAD"] {
        let answer = ask_without_network(nets.clone(), method).await;
        let (head, body) = answer.split_once("\r\n\r\n").expect("the end of the head");
        let lines: Vec<&str> = head
            .lines()
            .filter(|l| l.starts_with("X-Content-Type"))
            .collect();
        assert_eq!(lines, ["X-Content-Type-Options: nosniff"], "{method}");
        assert_eq!(body.is_empty(), method == "HEAD", "{method}");
    }
}

#[tokio::test]
async fn pac_without_a_network_lists_the_used_names() {
    let nets = NetDirectory::default();
    nets.set_used_sites(&NetSlotId::main(), &[used("stand"), used("x.local")]);

    let answer = ask_without_network(nets, "GET").await;

    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let (_, script) = answer.split_once("\r\n\r\n").unwrap();
    assert!(
        proxied(script, "stand") && proxied(script, "x.local"),
        "{script}"
    );
    assert!(!proxied(script, "other"), "{script}");
}
