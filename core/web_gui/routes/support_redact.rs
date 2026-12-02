//! `redact`: masks invite codes, network keys and page tokens in the text of the support report.
//!
//! Works on runs of key characters (letters, digits, `-`, `_`), so a secret glued to a label or a
//! `?token=` prefix is found as well. Forms masked: `mesh-invite1-…`/`mesh-invite2-…`, the raw key
//! `mesh2-…` or `mesh1-…`, the words key `word-word-<21 chars>-<52 chars>`, a page token (52 characters of the
//! token alphabet, or the live token itself) and the value after `token=`.

use crate::web_gui::token;

/// What replaces a secret.
pub(super) const MASK: &str = "<redacted>";

const INVITE_PREFIXES: [&str; 2] = ["mesh-invite1-", "mesh-invite2-"];
const RAW_KEY_PREFIXES: [&str; 2] = ["mesh2-", "mesh1-"];
const RAW_KEY_MIN: usize = 20;
const GROUP_CHARS: usize = 21;
const ROOT_CHARS: usize = 52;
const TOKEN_PARAM: &str = "token=";

fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn is_base32(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_alphabetic() || (b'2'..=b'7').contains(&b))
}

/// Byte offset in `run` where a secret starts, if the run holds one.
fn secret_start(run: &str) -> Option<usize> {
    let lower = run.to_ascii_lowercase();
    let invite = INVITE_PREFIXES.iter().filter_map(|p| lower.find(p)).min();
    invite
        .or_else(|| raw_key_start(&lower))
        .or_else(|| words_key_start(&lower))
}

fn raw_key_start(lower: &str) -> Option<usize> {
    let (at, prefix) = RAW_KEY_PREFIXES
        .iter()
        .filter_map(|p| lower.find(p).map(|at| (at, p)))
        .min()?;
    let tail = &lower[at + prefix.len()..];
    let body = tail
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("");
    (body.len() >= RAW_KEY_MIN && is_base32(body)).then_some(at)
}

fn words_key_start(lower: &str) -> Option<usize> {
    let mut offset = 0;
    let mut starts = Vec::new();
    let parts: Vec<&str> = lower.split('-').collect();
    for part in &parts {
        starts.push(offset);
        offset += part.len() + 1;
    }
    (0..parts.len().saturating_sub(3))
        .find(|&i| is_words_window(&parts[i..i + 4]))
        .map(|i| starts[i])
}

fn is_words_window(p: &[&str]) -> bool {
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase());
    word(p[0])
        && word(p[1])
        && p[2].len() == GROUP_CHARS
        && p[2].bytes().all(|b| b.is_ascii_alphanumeric())
        && p[3].len() == ROOT_CHARS
        && is_base32(p[3])
}

/// The run itself, or its non-secret head followed by the mask.
fn mask_run(run: &str) -> String {
    match secret_start(run) {
        Some(at) => format!("{}{MASK}", &run[..at]),
        None if token::is_well_formed(run) => MASK.to_string(),
        None => run.to_string(),
    }
}

/// After every `token=` the value is masked, whatever it looks like.
fn mask_token_params(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(TOKEN_PARAM) {
        let (head, tail) = rest.split_at(at + TOKEN_PARAM.len());
        out.push_str(head);
        let value_len = tail.find(|c: char| !is_key_char(c)).unwrap_or(tail.len());
        if value_len > 0 {
            out.push_str(MASK);
        }
        rest = &tail[value_len..];
    }
    out.push_str(rest);
    out
}

fn mask_runs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars() {
        if is_key_char(c) {
            run.push(c);
            continue;
        }
        out.push_str(&mask_run(&run));
        run.clear();
        out.push(c);
    }
    out.push_str(&mask_run(&run));
    out
}

/// The text with every secret replaced by `<redacted>`; `page_token` is the live page token, masked wherever it stands.
pub(super) fn redact(text: &str, page_token: &str) -> String {
    let text = match page_token.is_empty() {
        true => text.to_string(),
        false => text.replace(page_token, MASK),
    };
    mask_runs(&mask_token_params(&text))
}

#[cfg(test)]
#[path = "support_redact_tests.rs"]
mod tests;
