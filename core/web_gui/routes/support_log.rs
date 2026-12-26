//! The log files of the node for the support report: where they are and how to send them without secrets.
//! The report reads them line by line, so a long log does not fill the memory.

use std::convert::Infallible;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Take};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};

use axum::body::Body;
use bytes::Bytes;
use hyper::body::Frame;
use tokio::sync::mpsc;

use super::support_redact::redact;

/// The most bytes of one log file that go into the report.
const LIMIT: u64 = 16 * 1024 * 1024;
/// A part of the answer is sent when it reaches this size.
const PART: usize = 64 * 1024;
/// The number of parts that can wait for the client.
const QUEUE: usize = 2;

/// The log files in `dir`, the older one first. Without `node.log` there are none.
pub(super) fn log_files(dir: &Path) -> Vec<PathBuf> {
    // `node.log` can be a link: the older file is next to the real file.
    let Ok(current) = std::fs::canonicalize(dir.join("node.log")) else {
        return Vec::new();
    };
    if !current.is_file() {
        return Vec::new();
    }
    let old = current.with_file_name("node.old.log");
    [old, current].into_iter().filter(|p| p.is_file()).collect()
}

/// The report in parts: `head` as it is, the log files, then `tail`. The files are read on a blocking thread.
pub(super) fn log_parts(
    head: String,
    files: Vec<PathBuf>,
    token: String,
    tail: String,
) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel(QUEUE);
    drop(crate::node::output::spawn_blocking(move || {
        let mut send = |part| tx.blocking_send(part).is_ok();
        if send(head) && write_logs(&files, &token, LIMIT, &mut send) {
            send(tail);
        }
    }));
    rx
}

/// A response body over the parts of a report.
pub(crate) fn parts_body<T: Into<Bytes> + Send + 'static>(parts: mpsc::Receiver<T>) -> Body {
    Body::new(PartsBody(parts))
}

#[cfg(test)]
fn log_body(head: String, files: Vec<PathBuf>, token: String) -> Body {
    parts_body(log_parts(head, files, token, String::new()))
}

/// A response body over the parts that the reading thread sends.
struct PartsBody<T>(mpsc::Receiver<T>);

impl<T: Into<Bytes>> hyper::body::Body for PartsBody<T> {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        self.0
            .poll_recv(cx)
            .map(|part| part.map(|p| Ok(Frame::data(p.into()))))
    }
}

/// Collects text into parts. `false` from a method means that the receiver is closed.
struct Parts<'a> {
    buf: String,
    send: &'a mut dyn FnMut(String) -> bool,
}

impl Parts<'_> {
    fn push(&mut self, text: &str) -> bool {
        self.buf.push_str(text);
        self.buf.len() < PART || self.flush()
    }

    fn flush(&mut self) -> bool {
        self.buf.is_empty() || (self.send)(std::mem::take(&mut self.buf))
    }
}

/// Sends the masked text of `files`, at most the last `limit` bytes of each. Stops when `send` returns `false`,
/// and then returns `false` too. A file that cannot be read is named in the text and does not stop the rest.
fn write_logs(
    files: &[PathBuf],
    token: &str,
    limit: u64,
    send: &mut dyn FnMut(String) -> bool,
) -> bool {
    let mut parts = Parts {
        buf: String::new(),
        send,
    };
    for file in files {
        if !write_file(file, token, limit, &mut parts) {
            return false;
        }
    }
    parts.flush()
}

fn write_file(path: &Path, token: &str, limit: u64, parts: &mut Parts<'_>) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !parts.push(&format!("-- {name} --\n")) {
        return false;
    }
    copy_lines(path, token, limit, parts)
        .unwrap_or_else(|e| parts.push(&format!("(could not read the rest of this file: {e})\n")))
}

fn copy_lines(path: &Path, token: &str, limit: u64, parts: &mut Parts<'_>) -> io::Result<bool> {
    let (mut reader, skipped) = open_tail(path, limit)?;
    if skipped > 0
        && !parts.push(&format!(
            "(the first {skipped} bytes of this file are not in the report)\n"
        ))
    {
        return Ok(false);
    }
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        if !line.ends_with(b"\n") {
            line.push(b'\n');
        }
        if !parts.push(&redact(&String::from_utf8_lossy(&line), token)) {
            return Ok(false);
        }
        line.clear();
    }
    Ok(true)
}

/// A reader at the first whole line of the last `limit` bytes, and the number of bytes before it.
/// The end is the length of the file now: the file grows while the report goes out.
fn open_tail(path: &Path, limit: u64) -> io::Result<(BufReader<Take<File>>, u64)> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let from = len.saturating_sub(limit);
    // One byte earlier: a line that starts exactly at `from` stays whole.
    let seek = from.saturating_sub(1);
    file.seek(SeekFrom::Start(seek))?;
    let mut reader = BufReader::new(file.take(len - seek));
    if from == 0 {
        return Ok((reader, 0));
    }
    let cut = reader.read_until(b'\n', &mut Vec::new())?;
    Ok((reader, seek + cut as u64))
}

#[cfg(test)]
#[path = "support_log_tests.rs"]
mod tests;
