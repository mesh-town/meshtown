use super::{install_with as install, parse_users, secured_dirs, uninstall_with, Env};
use crate::cli::exit::UsageError;
use crate::tunnel::service::proto::{DATA, HELPER, PLIST, SOCKET};

/// A stand-in that records what changed the system; the questions it answers are not recorded.
struct Fake {
    root: bool,
    same: bool,
    loaded: bool,
    users: Vec<String>,
    dns_fails: bool,
    calls: Vec<String>,
}

impl Fake {
    fn new(same: bool, loaded: bool, users: &[&str]) -> Self {
        Self {
            root: true,
            same,
            loaded,
            users: users.iter().map(|u| u.to_string()).collect(),
            dns_fails: false,
            calls: Vec::new(),
        }
    }

    fn note(&mut self, call: &str) -> anyhow::Result<()> {
        self.calls.push(call.to_string());
        Ok(())
    }
}

impl Env for Fake {
    fn is_root(&self) -> bool {
        self.root
    }
    fn exe(&self) -> anyhow::Result<String> {
        Ok("/Applications/meshtown".to_string())
    }
    fn ask_admin(&mut self, argv: &[String]) -> anyhow::Result<()> {
        self.note(&format!("admin {}", argv.join(" ")))
    }
    fn make_data_dir(&mut self) -> anyhow::Result<()> {
        self.note("data dir")
    }
    fn users(&mut self) -> anyhow::Result<Vec<String>> {
        Ok(self.users.clone())
    }
    fn set_users(&mut self, users: &[String]) -> anyhow::Result<()> {
        self.note(&format!("users {}", users.join(",")))
    }
    fn helper_is(&mut self, _exe: &str) -> anyhow::Result<bool> {
        Ok(self.same)
    }
    fn copy_helper(&mut self, _exe: &str) -> anyhow::Result<()> {
        self.note("copy 0755")
    }
    fn write_plist(&mut self, text: &str) -> anyhow::Result<()> {
        assert!(text.contains(HELPER));
        self.note("plist 0644")
    }
    fn loaded(&mut self) -> anyhow::Result<bool> {
        Ok(self.loaded)
    }
    fn bootout(&mut self) -> anyhow::Result<()> {
        self.note("bootout")
    }
    fn bootstrap(&mut self) -> anyhow::Result<()> {
        self.note("bootstrap")
    }
    fn wait_socket(&mut self) -> anyhow::Result<()> {
        self.note("wait")
    }
    fn wall_open(&mut self) -> anyhow::Result<()> {
        self.note("wall open")
    }
    fn put_dns_back(&mut self) -> anyhow::Result<()> {
        self.note("dns back")?;
        match self.dns_fails {
            true => anyhow::bail!("no DNS"),
            false => Ok(()),
        }
    }
    fn remove_empty_dir(&mut self, path: &str) -> anyhow::Result<()> {
        self.note(&format!("remove empty {path}"))
    }
    fn remove(&mut self, path: &str) -> anyhow::Result<()> {
        self.note(&format!("remove {path}"))
    }
}

#[test]
fn fresh_install_copies_writes_bootstraps() {
    let mut env = Fake::new(false, false, &[]);
    install(&mut env, "501").unwrap();
    let want = [
        "data dir",
        "users 501",
        "copy 0755",
        "plist 0644",
        "bootout",
        "bootstrap",
        "wait",
    ];
    assert_eq!(env.calls, want);
}

#[test]
fn same_binary_running_does_nothing() {
    let mut env = Fake::new(true, true, &["501"]);
    install(&mut env, "501").unwrap();
    assert_eq!(env.calls, ["data dir", "plist 0644"]);
}

#[test]
fn new_uid_only_appends_user() {
    let mut env = Fake::new(true, true, &["501"]);
    install(&mut env, "502").unwrap();
    assert_eq!(env.calls, ["data dir", "users 501,502", "plist 0644"]);
}

#[test]
fn changed_binary_restarts() {
    let mut env = Fake::new(false, true, &["501"]);
    install(&mut env, "501").unwrap();
    let want = [
        "data dir",
        "copy 0755",
        "plist 0644",
        "bootout",
        "bootstrap",
        "wait",
    ];
    assert_eq!(env.calls, want);
}

#[test]
fn zero_uid_refused_nothing_touched() {
    for bad in ["0", "abc", "-1", ""] {
        let mut env = Fake::new(false, false, &[]);
        let err = install(&mut env, bad).unwrap_err();
        assert!(err.downcast_ref::<UsageError>().is_some());
        assert!(env.calls.is_empty());
    }
}

#[test]
fn uninstall_removes_all_and_opens_wall() {
    let mut env = Fake::new(true, true, &["501"]);
    uninstall_with(&mut env).unwrap();
    let want = [
        "bootout".to_string(),
        "wall open".to_string(),
        "dns back".to_string(),
        format!("remove {PLIST}"),
        format!("remove {HELPER}"),
        format!("remove {DATA}"),
        "remove empty /Library/Application Support/Mesh Town".to_string(),
        format!("remove {SOCKET}"),
    ];
    assert_eq!(env.calls, want);
}

#[test]
fn uninstall_puts_dns_back_before_removing_data() {
    let mut env = Fake::new(true, true, &["501"]);
    uninstall_with(&mut env).unwrap();
    let at = |what: &str| env.calls.iter().position(|c| c == what).unwrap();
    assert!(at("dns back") < at(&format!("remove {DATA}")));
}

#[test]
fn uninstall_goes_on_when_dns_put_back_fails() {
    let mut env = Fake::new(true, true, &["501"]);
    env.dns_fails = true;
    uninstall_with(&mut env).unwrap();
    assert_eq!(env.calls.last().unwrap(), &format!("remove {SOCKET}"));
}

#[test]
fn uninstall_not_root_asks_password() {
    let mut env = Fake::new(true, true, &["501"]);
    env.root = false;
    uninstall_with(&mut env).unwrap();
    assert_eq!(env.calls, ["admin tunnel-service uninstall"]);
}

#[test]
fn data_dirs_are_secured_with_their_parents() {
    let want = [
        "/Library/Application Support/Mesh Town",
        "/Library/Application Support/Mesh Town/tunnel",
    ];
    assert_eq!(secured_dirs(DATA), want);
}

#[test]
fn same_binary_not_loaded_bootstraps() {
    let mut env = Fake::new(true, false, &["501"]);
    install(&mut env, "501").unwrap();
    assert_eq!(
        env.calls,
        ["data dir", "plist 0644", "bootout", "bootstrap", "wait"]
    );
}

#[test]
fn users_read_error_is_not_empty_list() {
    use std::io::{Error, ErrorKind};
    let gone = Err(Error::from(ErrorKind::NotFound));
    assert!(parse_users(gone).unwrap().is_empty());
    let denied = Err(Error::from(ErrorKind::PermissionDenied));
    assert!(parse_users(denied).is_err());
    assert_eq!(
        parse_users(Ok("501\n502\n".to_string())).unwrap(),
        ["501", "502"]
    );
}
