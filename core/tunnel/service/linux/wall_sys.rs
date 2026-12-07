//! The seam over the real `nft`.

use std::io::Write;
use std::process::{Command, Stdio};

use super::Reply;

/// Runs `nft` with `args` and `LC_ALL=C` (the reading of its answer needs the English texts), feeds it `stdin`
/// if given and waits for it. A missing program is an error of kind `NotFound`.
pub(super) fn nft(args: &[&str], stdin: Option<&str>) -> std::io::Result<Reply> {
    let mut child = Command::new("nft")
        .env("LC_ALL", "C")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let wrote = match (stdin, child.stdin.take()) {
        (Some(text), Some(mut input)) => input.write_all(text.as_bytes()),
        _ => Ok(()),
    };
    // The input is closed here; the process is always waited for, also after a failed write.
    let out = child.wait_with_output()?;
    if let Err(e) = wrote {
        let said = String::from_utf8_lossy(&out.stderr);
        return Err(std::io::Error::new(
            e.kind(),
            format!("cannot write to nft: {e}: {}", said.trim()),
        ));
    }
    Ok(Reply {
        code: out.status.code(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}
