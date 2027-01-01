//! The seam over the real `nft`.

use std::process::Command;
use std::time::Duration;

use super::{nft_reply, Reply};
use crate::tunnel::service::unix::timed::run_command;

/// The same limit as for `pfctl` on macOS: other commands of the service wait while `nft` runs.
const WAIT: Duration = Duration::from_secs(10);

/// Runs `nft` with `args` and `LC_ALL=C` (the reading of its answer needs the English texts), feeds it `stdin`
/// if given and waits for it. A missing program is an error of kind `NotFound`. A failed write to the input is
/// not an error: the exit code tells the result.
pub(super) fn nft(args: &[&str], stdin: Option<&str>) -> std::io::Result<Reply> {
    let mut command = Command::new("nft");
    command.env("LC_ALL", "C").args(args);
    nft_reply(run_command(command, stdin, WAIT))
}
