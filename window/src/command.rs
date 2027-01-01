//! Lines the tray writes to the standard input of the window process.
//!
//! `open <url>` — go to the address and show the window. `load <url>` — go to the address; the window stays
//! hidden or behind, and the focus does not move. `show` — only show the window and give it focus. `proven` —
//! the node is proven: do the held load (see `gate`).
//! The error text never contains the line: an address can carry a session token.

/// One command from the tray.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Open(String),
    Load(String),
    Show,
    Proven,
}

impl Command {
    /// The address to go to.
    pub fn address(&self) -> Option<&str> {
        match self {
            Command::Open(url) | Command::Load(url) => Some(url),
            Command::Show | Command::Proven => None,
        }
    }

    /// Whether the command shows the window and gives it the focus.
    pub fn shows(&self) -> bool {
        match self {
            Command::Open(_) | Command::Show => true,
            Command::Load(_) | Command::Proven => false,
        }
    }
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
    if line == "proven" {
        return Ok(Command::Proven);
    }
    let Some((verb, url)) = line.split_once(' ') else {
        return Err("unknown command");
    };
    let make = match verb {
        "open" => Command::Open,
        "load" => Command::Load,
        _ => return Err("unknown command"),
    };
    match url.trim() {
        "" => Err("command without an address"),
        url => Ok(make(url.to_string())),
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
