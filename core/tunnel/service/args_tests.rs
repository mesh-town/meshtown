use clap::Parser;

use super::{ServiceArgs, ServiceCommand};

#[derive(Parser)]
struct Wrap {
    #[command(flatten)]
    args: ServiceArgs,
}

fn parse(line: &[&str]) -> Result<ServiceCommand, clap::Error> {
    let all = std::iter::once("service").chain(line.iter().copied());
    Wrap::try_parse_from(all).map(|w| w.args.command)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[test]
fn install_needs_a_sid() {
    assert_eq!(parse(&["run"]).unwrap(), ServiceCommand::Run);
    assert!(parse(&["install"]).is_err());
    assert!(parse(&["install", "--user", "WD"]).is_err());
    assert!(parse(&["install", "--user", "S-1-5-21-1-2-3"]).is_ok());
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[test]
fn run_and_install_are_parsed() {
    assert_eq!(parse(&["run"]).unwrap(), ServiceCommand::Run);
    let sid = "S-1-5-21-1-2-3-1001";
    let want = ServiceCommand::Install {
        user: sid.to_string(),
    };
    assert_eq!(parse(&["install", "--user", sid]).unwrap(), want);
    assert!(parse(&["run", "--user", sid]).is_err());
    assert!(parse(&[]).is_err());
}

#[test]
fn release_parses() {
    assert_eq!(parse(&["release"]).unwrap(), ServiceCommand::Release);
    assert!(parse(&["release", "now"]).is_err());
    assert!(parse(&["release", "--user", "S-1-5-21-1-2-3"]).is_err());
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn install_user_is_uid_on_unix() {
    let want = ServiceCommand::Install {
        user: "501".to_string(),
    };
    assert_eq!(parse(&["install", "--user", "501"]).unwrap(), want);
    assert!(parse(&["install", "--user", "abc"]).is_err());
    assert!(parse(&["install", "--user", "S-1-5-21-1-2-3"]).is_err());
}

#[test]
fn uninstall_parses() {
    assert_eq!(parse(&["uninstall"]).unwrap(), ServiceCommand::Uninstall);
    assert!(parse(&["uninstall", "now"]).is_err());
}
