use super::*;
use crate::members::network_key::format_managed_key;
use crate::members::words::generate_tail;
use crate::transport::net::NodeSecret;

thread_local! {
    static KEY: String = words_key();
}

type Seen = Vec<(String, String)>;

/// Answers each request in turn with the next reply and writes the calls down.
fn run_with(
    replies: Vec<Result<Value, (u16, &str)>>,
    explicit: bool,
) -> (anyhow::Result<Created>, Seen) {
    let mut seen: Seen = Vec::new();
    let mut replies = replies.into_iter();
    let base = if explicit { "/api/net/n2" } else { "/api" };
    let result = {
        let mut call = |method: &str, path: &str, _body: Option<&Value>| {
            seen.push((method.to_string(), path.to_string()));
            match replies.next().expect("a reply for the call") {
                Ok(v) => Ok(v),
                Err((status, code)) => Err(anyhow::Error::new(ApiError::from_reply(
                    status,
                    &json!({"error": code, "message": format!("refused: {code}")}).to_string(),
                ))),
            }
        };
        create_in(&mut call, base, explicit, "ourgame")
    };
    (result, seen)
}

fn made(key: &str) -> Result<Value, (u16, &'static str)> {
    Ok(json!({"key": key, "label": "ourgame", "restart": true}))
}

fn step(method: &str, path: &str) -> (String, String) {
    (method.to_string(), path.to_string())
}

#[test]
fn free_slot_one_call() {
    let (result, seen) = run_with(vec![made("k1")], false);
    let c = result.unwrap();
    assert_eq!((c.key.as_str(), c.new_slot), ("k1", None));
    assert_eq!(seen, [step("POST", "/api/network/create")]);
}

#[test]
fn network_present_without_net_adds_a_slot() {
    let added = Ok(json!({"slot": "k3j2", "fresh": true}));
    let (result, seen) = run_with(
        vec![Err((409, "network_present")), added, made("k2")],
        false,
    );
    let c = result.unwrap();
    assert_eq!(
        (c.key.as_str(), c.new_slot.as_deref()),
        ("k2", Some("k3j2"))
    );
    assert_eq!(
        seen,
        [
            step("POST", "/api/network/create"),
            step("POST", "/api/nets"),
            step("POST", "/api/net/k3j2/network/create"),
        ]
    );
}

#[test]
fn network_present_with_net_stops_without_a_second_call() {
    let (result, seen) = run_with(vec![Err((409, "network_present"))], true);
    let text = format!("{:#}", result.unwrap_err());
    assert!(text.contains("do not use --town"), "{text}");
    assert_eq!(seen, [step("POST", "/api/net/n2/network/create")]);
}

#[test]
fn too_many_nets_stops_with_its_message() {
    let replies = vec![Err((409, "network_present")), Err((409, "too_many_nets"))];
    let (result, seen) = run_with(replies, false);
    let text = format!("{:#}", result.unwrap_err());
    assert!(text.contains("refused: too_many_nets"), "{text}");
    assert_eq!(seen.len(), 2);
}

#[test]
fn nets_answer_without_slot_is_an_error() {
    let replies = vec![Err((409, "network_present")), Ok(json!({"fresh": true}))];
    let (result, seen) = run_with(replies, false);
    assert!(result.is_err());
    assert_eq!(seen.len(), 2);
}

#[test]
fn answer_without_key_is_an_error() {
    let (result, _) = run_with(vec![Ok(json!({"label": "ourgame"}))], false);
    assert!(result.is_err());
}

fn words_key() -> String {
    let root = NodeSecret::from_bytes(&[4; 32]).peer_id();
    format_managed_key(Some("ourgame"), &generate_tail().unwrap(), &root)
}

fn lines_for(flags: Flags, json: bool, new_slot: Option<&str>) -> Vec<Line> {
    let c = Created {
        body: json!({"key": "k1", "label": "ourgame"}),
        key: KEY.with(String::clone),
        new_slot: new_slot.map(str::to_string),
    };
    created_lines(&c, "ourgame", flags, json).unwrap()
}

fn flags(show_key: bool, raw: bool) -> Flags {
    Flags { show_key, raw }
}

fn key() -> String {
    KEY.with(String::clone)
}

fn warning() -> Line {
    Line::Err(KEY_WARNING.to_string())
}

#[test]
fn plain_create_prints_no_key() {
    let lines = lines_for(flags(false, false), false, None);
    let texts: Vec<&str> = lines
        .iter()
        .map(|l| match l {
            Line::Out(t) | Line::Err(t) => t.as_str(),
        })
        .collect();
    assert!(
        !lines.iter().any(|l| matches!(l, Line::Out(_))),
        "{lines:?}"
    );
    assert!(!texts.iter().any(|t| t.contains(&key())), "{texts:?}");
    assert!(!lines.contains(&warning()), "{lines:?}");
    let hint = texts.iter().find(|t| t.contains("invite")).expect("a hint");
    assert!(!hint.contains("--town"), "{hint}");
}

#[test]
fn show_key_prints_the_key_after_a_warning() {
    let lines = lines_for(flags(true, false), false, None);
    assert_eq!(lines[..2], [warning(), Line::Out(key())]);
}

#[test]
fn raw_prints_the_machine_form_after_a_warning() {
    let lines = lines_for(flags(false, true), false, None);
    assert_eq!(
        lines[..2],
        [warning(), Line::Out(raw_form(&key()).unwrap())]
    );
}

#[test]
fn json_prints_the_reply_and_no_key() {
    let lines = lines_for(flags(true, false), true, None);
    let body = json!({"key": "k1", "label": "ourgame"}).to_string();
    let outs: Vec<&Line> = lines.iter().filter(|l| matches!(l, Line::Out(_))).collect();
    assert_eq!(outs, [&Line::Out(body)]);
    assert!(!lines.contains(&warning()), "{lines:?}");
    assert!(!lines.contains(&Line::Out(key())), "{lines:?}");
}

#[test]
fn new_slot_hint_names_the_town() {
    let lines = lines_for(flags(false, false), false, Some("2"));
    let hint = Line::Err(format!(
        "To invite a person, run: {} invite --town 2",
        program_name()
    ));
    assert!(lines.contains(&hint), "{lines:?}");
    let number = Line::Err("The new town has the number 2.".to_string());
    assert!(lines.contains(&number), "{lines:?}");
}
