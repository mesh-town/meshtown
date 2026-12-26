//! `member log`: prints the log that the node reads from a member. The text comes from another device, so it
//! loses its control characters before it reaches the terminal.

use std::io::{self, ErrorKind, Read, Write};

use serde_json::Value;

use super::resolve::resolve_member;
use crate::cli::commands::client::Node;
use crate::member_log::frame::END_LINE;

/// A longer line is printed in parts.
const LONG_LINE: usize = 64 * 1024;
const NOT_COMPLETE: &str = "The log is not complete: the connection closed before the end.";

/// How the print of a log ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    Whole,
    /// The text stopped before its last line.
    Cut,
    /// Stdout was closed, for example by `| head`.
    ReaderGone,
}

pub(super) fn run(node: &Node, wanted: &str, list: &Value) -> anyhow::Result<()> {
    let id = resolve_member(&list["members"], wanted).map_err(anyhow::Error::msg)?;
    let body = node.stream(&node.net_path(&format!("members/log?id={id}")))?;
    match print_log(body, io::stdout().lock())? {
        End::Cut => Err(anyhow::anyhow!(NOT_COMPLETE)),
        End::Whole | End::ReaderGone => Ok(()),
    }
}

/// The line that is not printed yet, and what the last line was.
#[derive(Default)]
struct Lines {
    pending: Vec<u8>,
    /// A part of this line is printed already.
    long: bool,
    last_is_end: bool,
}

impl Lines {
    fn take(&mut self, bytes: &[u8], out: &mut impl Write) -> io::Result<()> {
        bytes
            .split_inclusive(|b| *b == b'\n')
            .try_for_each(|piece| {
                self.pending.extend_from_slice(piece);
                match piece.ends_with(b"\n") {
                    true => self.finish(out),
                    false => self.print_long(out),
                }
            })
    }

    fn print_long(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.pending.len() <= LONG_LINE {
            return Ok(());
        }
        let rest = self.pending.split_off(whole_chars(&self.pending));
        print(&self.pending, out)?;
        self.pending = rest;
        self.long = true;
        self.last_is_end = false;
        Ok(())
    }

    fn finish(&mut self, out: &mut impl Write) -> io::Result<()> {
        let line = self.pending.strip_suffix(b"\n").unwrap_or(&self.pending);
        self.last_is_end = !self.long && line == END_LINE.as_bytes();
        print(&self.pending, out)?;
        self.pending.clear();
        self.long = false;
        Ok(())
    }
}

/// The count of bytes that do not split the last UTF-8 character.
fn whole_chars(bytes: &[u8]) -> usize {
    let len = bytes.len();
    for back in 1..=len.min(3) {
        let need = match bytes[len - back] {
            0x80..=0xBF => continue,
            0xF0.. => 4,
            0xE0.. => 3,
            0xC0.. => 2,
            _ => 1,
        };
        return if need > back { len - back } else { len };
    }
    len
}

fn print(line: &[u8], out: &mut impl Write) -> io::Result<()> {
    let text: String = String::from_utf8_lossy(line)
        .chars()
        .filter(|c| matches!(c, '\n' | '\t') || !c.is_control())
        .collect();
    out.write_all(text.as_bytes())
}

fn print_log(body: impl Read, mut out: impl Write) -> anyhow::Result<End> {
    match copy(body, &mut out) {
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(End::ReaderGone),
        other => Ok(other?),
    }
}

/// Fails only on `out`: a failed read of `body` is the end of a text that was cut.
fn copy(mut body: impl Read, out: &mut impl Write) -> io::Result<End> {
    let mut lines = Lines::default();
    let mut buf = [0u8; 8192];
    let broken = loop {
        match body.read(&mut buf) {
            Ok(0) => break false,
            Ok(n) => lines.take(&buf[..n], out)?,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break true,
        }
    };
    // A line without its newline counts only when the text ended by itself.
    if !lines.pending.is_empty() {
        lines.finish(out)?;
        lines.last_is_end &= !broken;
    }
    out.flush()?;
    Ok(ended(lines.last_is_end))
}

fn ended(whole: bool) -> End {
    match whole {
        true => End::Whole,
        false => End::Cut,
    }
}

#[cfg(test)]
#[path = "log_tests.rs"]
mod tests;
