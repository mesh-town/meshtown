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

#[test]
fn install_needs_a_sid() {
    assert_eq!(parse(&["run"]).unwrap(), ServiceCommand::Run);
    assert!(parse(&["install"]).is_err());
    assert!(parse(&["install", "--user", "WD"]).is_err());
    assert!(parse(&["install", "--user", "S-1-5-21-1-2-3"]).is_ok());
}
