//! Lines the tray writes to the standard input of the window process.
//!
//! `open <url>` — go to the address and show the window. `show` — only show the window and give it focus.
//! The error text never contains the line: an address can carry a session token.

/// One command from the tray.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Open(String),
    Show,
}

/// Parses one input line (without the line end).
pub fn parse(line: &str) -> Result<Command, &'static str> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.is_empty() {
        return Err("empty line");
    }
    if line == "show" {
        return Ok(Command::Show);
    }
    match line.strip_prefix("open ") {
        Some(url) if !url.trim().is_empty() => Ok(Command::Open(url.trim().to_string())),
        Some(_) => Err("open without an address"),
        None => Err("unknown command"),
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
