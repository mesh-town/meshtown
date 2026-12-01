//! Console commands about checks (`check <domain>`, `checks`): parsing a console line.

use anyhow::Result;

/// A console command that relates to checks.
#[derive(Debug, PartialEq, Eq)]
pub enum CheckCommand {
    Check(String),
    Table,
}

/// Parses a console line if it is about checks; otherwise `None`.
pub fn parse_check_line(line: &str) -> Option<Result<CheckCommand>> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.as_slice() {
        ["checks"] => Some(Ok(CheckCommand::Table)),
        ["check", d] => Some(Ok(CheckCommand::Check((*d).to_string()))),
        ["check"] | ["check", _, ..] | ["checks", _, ..] => {
            Some(Err(anyhow::anyhow!("available: check <domain>, checks")))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "console_tests.rs"]
mod tests;
