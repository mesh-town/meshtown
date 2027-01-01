use super::{install_with, parse_users, secured_dirs, uninstall_with, Env};
use crate::cli::exit::UsageError;
#[cfg(target_os = "macos")]
use crate::tunnel::service::proto::PLIST;
#[cfg(target_os = "linux")]
use crate::tunnel::service::proto::UNIT as PLIST;
use crate::tunnel::service::proto::{DATA, HELPER, SOCKET};

#[cfg(not(target_os = "linux"))]
const TOP: &str = "/Library/Application Support";
#[cfg(target_os = "linux")]
const TOP: &str = "/var/lib";
/// The folder `uninstall` removes last when it is empty: the data folder itself on Linux, its parent on macOS.
#[cfg(not(target_os = "linux"))]
const DATA_PARENT: &str = "/Library/Application Support/Mesh Town";
#[cfg(target_os = "linux")]
const DATA_PARENT: &str = DATA;

fn install(env: &mut impl Env, user: &str) -> anyhow::Result<()> {
    install_with(env, user, |helper| format!("unit of {helper}"))
}

/// A stand-in that records what changed the system; the questions it answers are not recorded.
struct Fake {
    root: bool,
    same: bool,
    loaded: bool,
    users: Vec<String>,
    dns_fails: bool,
    load_fails: bool,
    socket_fails: bool,
    wall_fails: bool,
    unload_fails: bool,
    exe: String,
    unit: String,
    copied_from: String,
    calls: Vec<String>,
    check_fails: bool,
    /// The order of the check of the folder and of the first questions about the installed service.
    order: Vec<&'static str>,
}

impl Fake {
    fn new(same: bool, loaded: bool, users: &[&str]) -> Self {
        Self {
            root: true,
            same,
            loaded,
            users: users.iter().map(|u| u.to_string()).collect(),
            dns_fails: false,
            load_fails: false,
            socket_fails: false,
            wall_fails: false,
            unload_fails: false,
            exe: "/Applications/meshtown".to_string(),
            unit: String::new(),
            copied_from: String::new(),
            calls: Vec::new(),
            check_fails: false,
            order: Vec::new(),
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
        Ok(self.exe.clone())
    }
    fn ask_admin(&mut self, argv: &[String]) -> anyhow::Result<()> {
        self.note(&format!("admin {}", argv.join(" ")))
    }
    fn check_helper_dir(&mut self) -> anyhow::Result<()> {
        self.order.push("check");
        anyhow::ensure!(!self.check_fails, "open folder");
        Ok(())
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
        self.order.push("helper");
        Ok(self.same)
    }
    fn copy_helper(&mut self, exe: &str) -> anyhow::Result<()> {
        self.copied_from = exe.to_string();
        self.note("copy 0755")
    }
    fn write_unit(&mut self, text: &str) -> anyhow::Result<()> {
        assert!(text.contains(HELPER));
        self.unit = text.to_string();
        self.note("unit 0644")
    }
    fn loaded(&mut self) -> anyhow::Result<bool> {
        self.order.push("loaded");
        Ok(self.loaded)
    }
    fn unload(&mut self) -> anyhow::Result<()> {
        self.note("unload")?;
        anyhow::ensure!(!self.unload_fails, "unload refused");
        Ok(())
    }
    fn load(&mut self) -> anyhow::Result<()> {
        self.note("load")?;
        anyhow::ensure!(!self.load_fails, "load refused");
        Ok(())
    }
    fn wait_socket(&mut self) -> anyhow::Result<()> {
        self.note("wait")?;
        anyhow::ensure!(!self.socket_fails, "wait refused");
        Ok(())
    }
    fn wall_open(&mut self) -> anyhow::Result<()> {
        self.note("wall open")?;
        anyhow::ensure!(!self.wall_fails, "wall refused");
        Ok(())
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
fn fresh_install_copies_writes_loads() {
    let mut env = Fake::new(false, false, &[]);
    install(&mut env, "501").unwrap();
    let want = [
        "data dir",
        "users 501",
        "copy 0755",
        "unit 0644",
        "unload",
        "load",
        "wait",
    ];
    assert_eq!(env.calls, want);
}

#[test]
fn same_binary_running_does_nothing() {
    let mut env = Fake::new(true, true, &["501"]);
    install(&mut env, "501").unwrap();
    assert_eq!(env.calls, ["data dir", "unit 0644"]);
}

#[test]
fn new_uid_only_appends_user() {
    let mut env = Fake::new(true, true, &["501"]);
    install(&mut env, "502").unwrap();
    assert_eq!(env.calls, ["data dir", "users 501,502", "unit 0644"]);
}

#[test]
fn changed_binary_restarts() {
    let mut env = Fake::new(false, true, &["501"]);
    install(&mut env, "501").unwrap();
    let want = [
        "data dir",
        "copy 0755",
        "unit 0644",
        "unload",
        "load",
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
    uninstall_with(&mut env, PLIST, TOP).unwrap();
    let want = [
        "unload".to_string(),
        "wall open".to_string(),
        "dns back".to_string(),
        format!("remove {PLIST}"),
        format!("remove {HELPER}"),
        format!("remove {DATA}"),
        format!("remove empty {DATA_PARENT}"),
        format!("remove {SOCKET}"),
    ];
    assert_eq!(env.calls, want);
}

#[test]
fn uninstall_puts_dns_back_before_removing_data() {
    let mut env = Fake::new(true, true, &["501"]);
    uninstall_with(&mut env, PLIST, TOP).unwrap();
    let at = |what: &str| env.calls.iter().position(|c| c == what).unwrap();
    assert!(at("dns back") < at(&format!("remove {DATA}")));
}

#[test]
fn uninstall_goes_on_when_dns_put_back_fails() {
    let mut env = Fake::new(true, true, &["501"]);
    env.dns_fails = true;
    uninstall_with(&mut env, PLIST, TOP).unwrap();
    assert_eq!(env.calls.last().unwrap(), &format!("remove {SOCKET}"));
}

#[test]
fn uninstall_not_root_asks_password() {
    let mut env = Fake::new(true, true, &["501"]);
    env.root = false;
    uninstall_with(&mut env, PLIST, TOP).unwrap();
    assert_eq!(env.calls, ["admin tunnel-service uninstall"]);
}

/// A file that is there, and one that is not (the real path of the service may exist on a developer machine).
const THERE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
const MISSING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/no-such-unit-file");

#[test]
fn uninstall_not_root_with_unit_file_asks_password() {
    let mut env = Fake::new(true, false, &["501"]);
    env.root = false;
    uninstall_with(&mut env, THERE, TOP).unwrap();
    assert_eq!(env.calls, ["admin tunnel-service uninstall"]);
}

#[test]
fn uninstall_not_root_without_service_asks_nothing() {
    let mut env = Fake::new(true, false, &["501"]);
    env.root = false;
    uninstall_with(&mut env, MISSING, TOP).unwrap();
    assert!(env.calls.is_empty(), "{:?}", env.calls);
}

#[test]
fn uninstall_not_root_with_loaded_service_asks_password() {
    let mut env = Fake::new(true, true, &["501"]);
    env.root = false;
    uninstall_with(&mut env, MISSING, TOP).unwrap();
    assert_eq!(env.calls, ["admin tunnel-service uninstall"]);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn data_dirs_are_secured_with_their_parents() {
    let want = [
        "/Library/Application Support/Mesh Town",
        "/Library/Application Support/Mesh Town/tunnel",
    ];
    assert_eq!(secured_dirs(DATA, TOP), want);
}

/// On Linux the data folder sits directly in `/var/lib`, which is root's: only the data folder is secured.
#[test]
fn secured_dirs_linux_is_data_only() {
    let want = ["/var/lib/meshtown-tunnel"];
    assert_eq!(secured_dirs("/var/lib/meshtown-tunnel", "/var/lib"), want);
}

/// The unit starts the copy of the program, not the program the user ran (it may be outside the system folders).
#[test]
fn unit_runs_the_copy_not_the_program() {
    let exe = "/opt/user-bin/meshtown";
    let mut env = Fake::new(false, false, &[]);
    env.exe = exe.to_string();
    install(&mut env, "501").unwrap();
    assert_eq!(env.unit, format!("unit of {HELPER}"));
    assert!(!env.unit.contains(exe), "{}", env.unit);
    assert_eq!(env.copied_from, exe);
}

#[test]
fn same_binary_not_loaded_loads() {
    let mut env = Fake::new(true, false, &["501"]);
    install(&mut env, "501").unwrap();
    assert_eq!(
        env.calls,
        ["data dir", "unit 0644", "unload", "load", "wait"]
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

#[test]
fn failed_load_opens_the_wall() {
    let mut env = Fake::new(false, true, &["501"]);
    env.load_fails = true;
    let err = install(&mut env, "501").unwrap_err();
    assert!(err.to_string().contains("load refused"), "{err}");
    assert_eq!(
        &env.calls[env.calls.len() - 3..],
        ["unload", "load", "wall open"]
    );
    assert!(!env.calls.contains(&"wait".to_string()));
}

#[test]
fn service_that_never_answers_opens_the_wall() {
    let mut env = Fake::new(false, true, &["501"]);
    env.socket_fails = true;
    let err = install(&mut env, "501").unwrap_err();
    assert!(err.to_string().contains("wait refused"), "{err}");
    let tail = &env.calls[env.calls.len() - 4..];
    assert_eq!(tail, ["unload", "load", "wait", "wall open"]);
}

#[test]
fn wall_that_cannot_open_keeps_the_first_error() {
    let mut env = Fake::new(false, true, &["501"]);
    env.load_fails = true;
    env.wall_fails = true;
    let err = install(&mut env, "501").unwrap_err();
    assert!(err.to_string().contains("load refused"), "{err}");
    assert!(!format!("{err:#}").contains("wall refused"), "{err:#}");
}

#[test]
fn restart_that_works_leaves_the_wall() {
    let mut env = Fake::new(false, true, &["501"]);
    install(&mut env, "501").unwrap();
    assert!(!env.calls.contains(&"wall open".to_string()));
}

#[test]
fn failed_unload_leaves_the_wall() {
    let mut env = Fake::new(false, true, &["501"]);
    env.unload_fails = true;
    assert!(install(&mut env, "501").is_err());
    assert!(!env.calls.contains(&"load".to_string()));
    assert!(!env.calls.contains(&"wall open".to_string()));
}

#[test]
fn an_open_folder_stops_the_install_before_any_change() {
    let mut env = Fake::new(false, false, &[]);
    env.check_fails = true;
    let err = install(&mut env, "501").unwrap_err();
    assert!(err.to_string().contains("open folder"), "{err}");
    assert!(env.calls.is_empty(), "{:?}", env.calls);
    assert_eq!(env.order, ["check"]);
}

#[test]
fn the_folder_is_checked_once_before_the_install() {
    let mut env = Fake::new(true, true, &["501"]);
    install(&mut env, "501").unwrap();
    assert_eq!(env.order, ["check", "loaded", "helper"]);
}
