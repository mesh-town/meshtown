//! Tests for `start.rs`: the startup announce text.

use super::*;

fn url(n: u8) -> String {
    format!("http://127.0.0.{n}:7070/")
}

mod announce_text {
    use super::*;

    #[test]
    fn without_password_says_ten_minutes_once() {
        let text = announce_text(&[url(1)], false);
        assert!(text.contains("10 minutes"), "{text}");
        assert!(text.contains("single use"), "{text}");
        assert!(text.contains(&url(1)), "{text}");
        assert!(text.starts_with("Mesh Town page: "), "{text}");
    }

    #[test]
    fn with_password_says_by_password() {
        let text = announce_text(&[url(1)], true);
        assert!(text.contains("password sign-in"), "{text}");
        assert!(!text.contains("10 minutes"), "{text}");
        assert!(text.starts_with("Mesh Town page: "), "{text}");
    }

    #[test]
    fn two_urls_joined() {
        let text = announce_text(&[url(1), url(2)], true);
        assert!(
            text.contains(&format!("{} or {}", url(1), url(2))),
            "{text}"
        );
    }
}

mod public_line {
    use super::*;

    fn addrs() -> Vec<IfaceAddr> {
        vec![
            ("eth0".to_string(), "203.0.113.5".parse().unwrap()),
            ("eth1".to_string(), "198.51.100.7".parse().unwrap()),
        ]
    }

    const HEAD: &str =
        "The Mesh Town page does not open on public addresses: eth0 203.0.113.5, eth1 198.51.100.7.";

    #[test]
    fn public_line_lists_addresses() {
        assert_eq!(public_line(&addrs(), true, 7777).as_deref(), Some(HEAD));
    }

    #[test]
    fn public_line_adds_ssh_without_lan() {
        let want = format!(
            "{HEAD} To open the page from another computer, run there: ssh -L 7777:127.0.0.1:7777 <this server>."
        );
        assert_eq!(public_line(&addrs(), false, 7777), Some(want));
    }

    #[test]
    fn public_line_none_without_public() {
        assert_eq!(public_line(&[], false, 7777), None);
    }
}
