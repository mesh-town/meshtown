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

mod warn_lines {
    use super::*;

    fn nets() -> Vec<IfaceAddr> {
        vec![
            ("br-lan".to_string(), "192.168.1.1".parse().unwrap()),
            ("eth1".to_string(), "10.0.0.2".parse().unwrap()),
        ]
    }

    #[test]
    fn warn_lines_name_networks_and_commands() {
        let want = vec![
            "The Mesh Town page is open to devices in these networks: br-lan 192.168.1.1, eth1 10.0.0.2. The page does not encrypt the connection.".to_string(),
            "To allow only this computer, run: meshtown access page localhost. To keep these networks and stop this message, run: meshtown access page localnet.".to_string(),
        ];
        assert_eq!(warn_lines(&nets(), false), want);
    }

    #[test]
    fn warn_lines_empty_when_chosen() {
        assert!(warn_lines(&nets(), true).is_empty());
    }

    #[test]
    fn warn_lines_empty_without_networks() {
        assert!(warn_lines(&[], false).is_empty());
    }
}

mod report_for_members {
    use std::time::Duration;

    use crate::config::config_file::{self, CliOverrides, ConfigSource, PathRule};
    use crate::member_log::source::ReportSource;
    use crate::web_gui::test_host::{config_with_key, slot_handle, FakeHost, SnapNode};
    use crate::web_gui::{start_web_page, WebHandle, WebOptions};

    async fn page(dir: &std::path::Path) -> WebHandle {
        let source = ConfigSource::File {
            path: dir.join("config.json"),
            may_create: true,
            rule: PathRule::Explicit,
        };
        let run = config_file::prepare(&source, &CliOverrides::default(), true, 0).expect("a run");
        let opts = WebOptions {
            enabled: true,
            port: 0,
            token_dir: Some(dir.to_path_buf()),
            fixed_token: None,
            drain: Duration::from_millis(100),
        };
        let node = SnapNode::new(Default::default());
        let slot = slot_handle("main", node, config_with_key(None));
        let host = FakeHost::new(vec![slot]);
        start_web_page(opts, &run, host).await.expect("a page")
    }

    #[tokio::test]
    async fn a_stopped_page_gives_no_report() {
        let dir = std::env::temp_dir().join(format!("page-report-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let page = self::page(&dir).await;
        let source = ReportSource::process();
        assert!(source.report().await.is_some(), "a running page gives it");
        assert!(page.shutdown(Duration::from_secs(5)).await);
        assert!(
            source.report().await.is_none(),
            "a stopped page still gives"
        );
        let second = self::page(&dir).await;
        assert!(source.report().await.is_some(), "a new page gives it again");
        assert!(second.shutdown(Duration::from_secs(5)).await);
        let _ = std::fs::remove_dir_all(dir);
    }
}
