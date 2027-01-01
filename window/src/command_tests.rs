use super::*;

#[test]
fn open_line_parses_url() {
    let got = parse("open http://127.0.0.1:7777/?token=abc\n");
    assert_eq!(
        got,
        Ok(Command::Open(
            "http://127.0.0.1:7777/?token=abc".to_string()
        ))
    );
}

#[test]
fn show_line_parses() {
    assert_eq!(parse("show"), Ok(Command::Show));
    assert_eq!(parse("show\r\n"), Ok(Command::Show));
}

#[test]
fn unknown_line_is_error() {
    assert!(parse("quit").is_err());
    assert!(parse("open").is_err());
    assert!(parse("open   ").is_err());
    assert!(parse("showx").is_err());
    let err = parse("secret-token-line").unwrap_err();
    assert!(!err.contains("secret"));
}

#[test]
fn empty_line_is_error() {
    assert!(parse("").is_err());
    assert!(parse("\n").is_err());
}

#[test]
fn load_is_parsed() {
    let url = "http://127.0.0.1:7777/?token=abc#peers";
    let got = parse(&format!("load {url}\n"));
    assert_eq!(got, Ok(Command::Load(url.to_string())));
    assert!(parse("load").is_err());
    assert!(parse("load   ").is_err());
}

#[test]
fn only_open_and_show_bring_the_window_up() {
    let open = Command::Open("a".to_string());
    let load = Command::Load("a".to_string());
    assert!(open.shows() && Command::Show.shows() && !load.shows());
    assert_eq!(
        (open.address(), load.address(), Command::Show.address()),
        (Some("a"), Some("a"), None)
    );
}

#[test]
fn first_line_load_is_refused() {
    let first = parse("load http://127.0.0.1:7777/").unwrap();
    assert_eq!(crate::nav::Origin::from_first_command(&first), None);
}
