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
