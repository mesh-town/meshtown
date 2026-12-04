use super::*;

#[test]
fn token_is_not_logged() {
    let url = "http://127.0.0.1:7777/page?token=SECRET123&a=b#frag-SECRET";
    let shown = redact(url);
    assert_eq!(shown, "http://127.0.0.1:7777/page");
    assert!(!shown.contains("SECRET"));
    assert_eq!(
        redact("http://127.0.0.1:7777/#SECRET"),
        "http://127.0.0.1:7777/"
    );
    assert_eq!(redact("http://127.0.0.1:7777/"), "http://127.0.0.1:7777/");
}
