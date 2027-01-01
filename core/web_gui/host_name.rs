//! Parsing of the `Host` value `<label>.meshtown[:<port>]` that a page opened through the mesh carries.

use std::net::IpAddr;

use super::control::OwnName;
use crate::members::host_label;

/// The only domain suffix accepted besides the socket literal.
const SUFFIX: &str = ".meshtown";

/// The shortest start of the id that members add to a name, to tell two equal names apart.
const MIN_ID_START: usize = 4;

/// Whether `value` is `<label>.meshtown` or `<label>.meshtown:<port>`: one label of `[a-z0-9-]`
/// (1–63 characters, letter case ignored), a decimal port in 1–65535.
pub(super) fn is_mesh_host_name(value: &str) -> bool {
    let (name, port) = split_port(value);
    port.is_none_or(is_port) && strip_suffix_ci(name).is_some_and(is_label)
}

/// Whether the label of `value` is the address of one of the `names`.
pub(super) fn is_own_label(value: &str, names: &[OwnName]) -> bool {
    let (name, _) = split_port(value);
    let label = strip_suffix_ci(name).map(str::to_ascii_lowercase);
    label.is_some_and(|label| names.iter().any(|own| is_label_of(&label, own)))
}

/// The host label of the name, or that label, `-` and at least `MIN_ID_START` characters of the start
/// of the id. Members find a node by the same two forms.
fn is_label_of(label: &str, own: &OwnName) -> bool {
    let base = host_label(&own.name);
    if label == base {
        return true;
    }
    let tail = label.strip_prefix(&base).and_then(|r| r.strip_prefix('-'));
    tail.is_some_and(|t| t.len() >= MIN_ID_START && own.id.starts_with(t))
}

/// Whether the request came from this very machine (`127.0.0.0/8`, `::1`).
pub(super) fn is_loopback_client(ip: IpAddr) -> bool {
    ip.to_canonical().is_loopback()
}

fn split_port(value: &str) -> (&str, Option<&str>) {
    match value.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (value, None),
    }
}

fn strip_suffix_ci(name: &str) -> Option<&str> {
    let cut = name.len().checked_sub(SUFFIX.len())?;
    let tail = name.get(cut..)?;
    tail.eq_ignore_ascii_case(SUFFIX).then(|| &name[..cut])
}

fn is_port(text: &str) -> bool {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits && text.len() <= 5 && text.parse::<u32>().is_ok_and(|p| (1..=65535).contains(&p))
}

fn is_label(text: &str) -> bool {
    let sized = (1..=63).contains(&text.len());
    sized && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[cfg(test)]
#[path = "host_name_tests.rs"]
mod tests;
