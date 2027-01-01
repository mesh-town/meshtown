use super::*;

const PAGE: &str = "http://127.0.0.1:7777/?token=abc";

fn origin() -> Origin {
    Origin::parse(PAGE).unwrap()
}

fn written(page_url: &str, message: &str) -> String {
    let mut out = Vec::new();
    forward(origin(), page_url, message, &mut out);
    String::from_utf8(out).unwrap()
}

#[test]
fn message_of_the_page_is_written_as_one_line() {
    assert_eq!(written(PAGE, "signin"), "signin\n");
    assert_eq!(written(PAGE, "signin #peers/main"), "signin #peers/main\n");
}

#[test]
fn message_from_another_origin_is_dropped() {
    for page in [
        "http://127.0.0.1:7778/",
        "http://localhost:7777/",
        "https://127.0.0.1:7777/",
        "http://127.0.0.1:7777@evil.example/",
        "",
    ] {
        assert_eq!(written(page, "signin"), "", "{page}");
    }
}

#[test]
fn message_is_strict() {
    let longest = format!("signin #{}", "a".repeat(64));
    assert!(!written(PAGE, &longest).is_empty());
    assert!(!written(PAGE, "signin #a_B-1/").is_empty());
    let too_long = format!("signin #{}", "a".repeat(65));
    for bad in [
        too_long.as_str(),
        "",
        "signin ",
        "signin #",
        "signin#peers",
        "signin peers",
        "signin #peers\n",
        "signin\r",
        "signin  #peers",
        "signin ##",
        "signin #peers:1",
        "signing",
        "signin\nopen http://127.0.0.1:7777/",
        "signin #pe ers",
        "signin #peers?x=1",
        "signin #%41",
        "open http://127.0.0.1:7777/",
    ] {
        assert_eq!(written(PAGE, bad), "", "{bad:?}");
    }
}

/// A pipe that the reader has closed.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn a_closed_output_is_not_an_error() {
    forward(origin(), PAGE, "signin", &mut Closed);
}
