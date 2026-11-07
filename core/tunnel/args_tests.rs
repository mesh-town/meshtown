use clap::Parser;

use super::args::{read_token, HelperArgs, Mode};

#[derive(Parser)]
struct Wrap {
    #[command(flatten)]
    args: HelperArgs,
}

fn parse(line: &[&str]) -> Result<Wrap, clap::Error> {
    Wrap::try_parse_from(std::iter::once("helper").chain(line.iter().copied()))
}

#[test]
fn restore_needs_state() {
    assert!(parse(&["--restore"]).is_err());
    let w = parse(&["--restore", "--state", "/x/state.json"]).expect("restore with a state file");
    assert!(matches!(w.args.mode(), Mode::Restore { .. }));
}

#[test]
fn run_needs_all_its_parts() {
    assert!(parse(&["--state", "/x/s", "--socks", "1080"]).is_err());
    let full = [
        "--state",
        "/x/s",
        "--socks",
        "1080",
        "--parent",
        "7",
        "--control",
        "9000",
        "--token-file",
        "/x/t",
    ];
    let w = parse(&full).expect("full run line");
    assert!(matches!(w.args.mode(), Mode::Run(spec) if spec.socks == 1080 && spec.control == 9000));
}

#[test]
fn restore_refuses_run_flags() {
    assert!(parse(&["--restore", "--state", "/x/s", "--socks", "1080"]).is_err());
}

#[test]
fn token_read_from_file() {
    let dir = tempfile_dir("token");
    let file = dir.join("t");
    std::fs::write(&file, "s3cret\nignored\n").unwrap();
    assert_eq!(read_token(&file).unwrap(), "s3cret");
    assert!(read_token(&dir.join("missing")).is_err());
    std::fs::write(&file, "\n").unwrap();
    assert!(read_token(&file).is_err());
}

/// A fresh directory under the system temporary one, named by the test.
pub(super) fn tempfile_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("meshtown-tunnel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
