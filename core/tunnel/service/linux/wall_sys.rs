//! The seam over the real `nft`.

use std::io::Write;
use std::process::{Command, Stdio};

use super::Reply;

/// Runs `nft` with `args`, feeds it `stdin` if given and waits for it. A missing program is an error of kind
/// `NotFound`.
pub(super) fn nft(args: &[&str], stdin: Option<&str>) -> std::io::Result<Reply> {
    let mut child = Command::new("nft")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    if let (Some(text), Some(mut input)) = (stdin, child.stdin.take()) {
        input.write_all(text.as_bytes())?;
    }
    let out = child.wait_with_output()?;
    Ok(Reply {
        code: out.status.code(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}
