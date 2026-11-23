//! One connection of the pipe: one request line in, one answer line out, then it is closed. The code here works
//! over any stream and takes the pid of the client as a number, so the decisions are tested without Windows.

#![cfg_attr(not(windows), allow(dead_code))]

use std::future::Future;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

use super::proto::MAX_REQUEST;

/// How long a client may take to send its line.
pub(crate) const READ_LIMIT: Duration = Duration::from_secs(5);

/// Reads the request of the connection, asks `handle` (with the pid of the client) for the answer and writes
/// it. A line longer than `MAX_REQUEST`, a line that is not text, and a client that is silent for `READ_LIMIT`
/// are not answered: `handle` is not called and the connection is dropped.
pub(crate) async fn serve_connection<S, H, F>(stream: S, pid: u32, handle: H)
where
    S: AsyncRead + AsyncWrite + Unpin,
    H: FnOnce(u32, String) -> F,
    F: Future<Output = String>,
{
    let (read, mut write) = tokio::io::split(stream);
    let Some(line) = read_request(read).await else {
        return;
    };
    let answer = handle(pid, line).await;
    let _ = write.write_all(format!("{answer}\n").as_bytes()).await;
    let _ = write.flush().await;
    let _ = write.shutdown().await;
}

async fn read_request<R: AsyncRead + Unpin>(read: R) -> Option<String> {
    // One byte more than the limit, so that a longer line is seen as such.
    let mut reader = BufReader::new(read.take(MAX_REQUEST as u64 + 1));
    let mut line = Vec::new();
    let got = tokio::time::timeout(READ_LIMIT, reader.read_until(b'\n', &mut line)).await;
    let got = got.ok()?.ok()?;
    if got == 0 || line.len() > MAX_REQUEST {
        return None;
    }
    String::from_utf8(line).ok()
}

#[cfg(test)]
#[path = "pipe_tests.rs"]
mod tests;
