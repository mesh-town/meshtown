use std::path::{Path, PathBuf};

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vpn_session_tests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A process folder with a `stat` line and, when given, an `environ`.
fn proc(root: &Path, pid: u32, name: &str, parent: u32, environ: Option<&str>) {
    let dir = root.join(pid.to_string());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("stat"),
        format!("{pid} ({name}) S {parent} 1 1 0\n"),
    )
    .unwrap();
    if let Some(text) = environ {
        std::fs::write(dir.join("environ"), text.replace('|', "\0")).unwrap();
    }
}

fn no_env(_: &str) -> Option<String> {
    None
}

#[test]
fn console_login_is_local() {
    let root = scratch("console");
    proc(&root, 1, "systemd", 0, None);
    proc(&root, 50, "login", 1, None);
    proc(&root, 60, "bash", 50, Some("HOME=/root|"));
    proc(&root, 70, "meshtown", 60, None);
    assert_eq!(classify(&root, &no_env, 70), Session::Local);
}

#[test]
fn own_env_gives_client() {
    let root = scratch("own");
    proc(&root, 1, "systemd", 0, None);
    proc(&root, 60, "bash", 1, None);
    proc(&root, 70, "meshtown", 60, None);
    let env =
        |k: &str| (k == "SSH_CONNECTION").then(|| "192.168.1.9 5000 192.168.1.2 22".to_string());
    let client = "192.168.1.9".parse().ok();
    assert_eq!(classify(&root, &env, 70), Session::Ssh(client));
}

#[test]
fn ancestor_env_gives_client() {
    let root = scratch("ancestor");
    proc(&root, 1, "systemd", 0, None);
    proc(
        &root,
        55,
        "bash",
        1,
        Some("SSH_CONNECTION=10.1.1.4 4000 10.1.1.1 22|"),
    );
    proc(&root, 60, "su", 55, None);
    proc(&root, 65, "bash", 60, Some("HOME=/root|"));
    proc(&root, 70, "meshtown", 65, None);
    let client = "10.1.1.4".parse().ok();
    assert_eq!(classify(&root, &no_env, 70), Session::Ssh(client));
}

#[test]
fn sudo_under_sshd_is_ssh_without_address() {
    let root = scratch("sudo");
    proc(&root, 1, "systemd", 0, None);
    proc(&root, 40, "sshd", 1, None);
    proc(&root, 50, "sshd-session", 40, None);
    proc(&root, 60, "bash", 50, None);
    proc(&root, 65, "sudo", 60, None);
    proc(&root, 70, "meshtown", 65, None);
    assert_eq!(classify(&root, &no_env, 70), Session::Ssh(None));
}

#[test]
fn tmux_is_unknown_even_with_ssh_env() {
    let root = scratch("tmux");
    proc(&root, 1, "systemd", 0, None);
    proc(&root, 60, "bash", 1, None);
    proc(&root, 70, "meshtown", 60, None);
    let env = |k: &str| match k {
        "TMUX" => Some("/tmp/tmux-0/default,1,0".to_string()),
        "SSH_CONNECTION" => Some("192.168.1.9 5000 192.168.1.2 22".to_string()),
        _ => None,
    };
    assert_eq!(classify(&root, &env, 70), Session::Unknown);
}

#[test]
fn screen_ancestor_is_unknown() {
    let root = scratch("screen");
    proc(&root, 1, "systemd", 0, None);
    proc(&root, 40, "SCREEN", 1, None);
    proc(&root, 60, "bash", 40, None);
    proc(&root, 70, "meshtown", 60, None);
    assert_eq!(classify(&root, &no_env, 70), Session::Unknown);
    let other = scratch("tmux-name");
    proc(&other, 1, "systemd", 0, None);
    proc(&other, 40, "tmux: server", 1, None);
    proc(&other, 70, "meshtown", 40, None);
    assert_eq!(classify(&other, &no_env, 70), Session::Unknown);
}

#[test]
fn unreadable_stat_is_unknown() {
    let root = scratch("unreadable");
    proc(&root, 1, "systemd", 0, None);
    proc(&root, 70, "meshtown", 60, None);
    assert_eq!(classify(&root, &no_env, 70), Session::Unknown);
    let bad = scratch("garbage");
    proc(&bad, 70, "meshtown", 60, None);
    std::fs::create_dir_all(bad.join("60")).unwrap();
    std::fs::write(bad.join("60/stat"), "garbage").unwrap();
    assert_eq!(classify(&bad, &no_env, 70), Session::Unknown);
}

#[test]
fn name_with_parenthesis_parsed() {
    assert_eq!(
        parse_stat("12 (tmux: server) S 1 5 5 0"),
        Some(("tmux: server".to_string(), 1))
    );
    assert_eq!(
        parse_stat("12 (a) b (c)) S 7 5 5 0"),
        Some(("a) b (c)".to_string(), 7))
    );
    assert_eq!(parse_stat("12 no brackets"), None);
}

#[test]
fn loop_of_parents_ends() {
    let root = scratch("loop");
    proc(&root, 70, "meshtown", 80, None);
    proc(&root, 80, "bash", 70, None);
    assert_eq!(classify(&root, &no_env, 70), Session::Unknown);
}

#[test]
fn mosh_is_refused_even_with_ssh_env() {
    let root = scratch("mosh");
    proc(&root, 1, "systemd", 0, None);
    proc(&root, 40, "mosh-server", 1, None);
    proc(
        &root,
        60,
        "bash",
        40,
        Some("SSH_CONNECTION=192.168.1.9 5000 192.168.1.2 22|"),
    );
    proc(&root, 70, "meshtown", 60, None);
    let env =
        |k: &str| (k == "SSH_CONNECTION").then(|| "192.168.1.9 5000 192.168.1.2 22".to_string());
    assert_eq!(classify(&root, &env, 70), Session::Ssh(None));
    assert_eq!(classify(&root, &no_env, 70), Session::Ssh(None));
}
