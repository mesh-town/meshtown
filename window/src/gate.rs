//! The load rule of the window for the addresses of the node page. The window loads such an address only
//! after the tray said that the node is proven. This file does not use `wry`.
//!
//! - A command (`open`, `load`) gives a permit for one load of its address.
//! - A change of the section (`#…`) loads nothing new and passes.
//! - Any other load is refused and held. The window writes `check`, and `proven` runs the held load.

use std::cell::RefCell;
use std::io::Write;

use crate::command::Command;
use crate::log;
use crate::nav::{self, Origin};

/// The web view, as far as the rule needs it. `load_url` and `reload` give `false` on an error.
pub trait Page {
    fn url(&self) -> Option<String>;
    fn load_url(&self, url: &str) -> bool;
    fn reload(&self) -> bool;
}

/// What `proven` asks of the web view.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Reload,
    Load(String),
}

/// A refused load.
#[derive(Debug)]
enum Held {
    Reload,
    Load(String),
}

#[derive(Debug, Default)]
pub struct Gate {
    permit: Option<String>,
    held: Option<Held>,
    loads: u64,
}

impl Gate {
    /// A load that the tray asks for. It drops the held load. Returns the address to load: each load has its
    /// own number, so no load is a change of the section of an earlier one.
    pub fn load(&mut self, url: &str) -> String {
        self.held = None;
        self.loads += 1;
        let url = numbered(url, self.loads);
        self.permit = Some(url.clone());
        url
    }

    /// The decision for a navigation to an own address: true loads it. The permit comes first, because some
    /// systems already give the new address as the current one.
    pub fn decide(&mut self, current: Option<&str>, url: &str) -> bool {
        if self.permit.as_deref() == Some(url) {
            self.permit = None;
            return true;
        }
        if current.is_some_and(|c| is_section_change(c, url)) {
            return true;
        }
        self.held = Some(match current == Some(url) {
            true => Held::Reload,
            false => Held::Load(url.to_string()),
        });
        false
    }

    /// Holds a load of `url` that no navigation asked for.
    pub fn ask(&mut self, url: &str) {
        self.held = Some(Held::Load(url.to_string()));
    }

    /// The node is proven: the held load gets a permit. A reload needs the current address.
    pub fn proven(&mut self, current: Option<&str>) -> Option<Step> {
        match self.held.take()? {
            Held::Reload => {
                self.permit = Some(current.filter(|c| !c.is_empty())?.to_string());
                Some(Step::Reload)
            }
            Held::Load(url) => Some(Step::Load(self.load(&url))),
        }
    }

    /// The web view did not take the load: its permit ends.
    pub fn failed(&mut self) {
        self.permit = None;
    }
}

/// `url` with the parameter `w=<number>` in place of an earlier one. The section stays at the end.
fn numbered(url: &str, number: u64) -> String {
    let (front, section) = url.split_at(url.find('#').unwrap_or(url.len()));
    let (path, query) = front.split_once('?').unwrap_or((front, ""));
    // The web view adds the root path itself; the permit must hold the same text.
    let root = match path.trim_start_matches("http://").contains('/') {
        true => "",
        false => "/",
    };
    let mark = format!("w={number}");
    let mut params: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("w="))
        .collect();
    params.push(&mark);
    format!("{path}{root}?{}{section}", params.join("&"))
}

/// True when `url` differs from `current` only by a section that is not empty.
fn is_section_change(current: &str, url: &str) -> bool {
    let cut = |u: &str| match u.split_once('#') {
        Some((base, section)) => (base.to_string(), section.to_string()),
        None => (u.to_string(), String::new()),
    };
    let (old, new) = (cut(current), cut(url));
    !new.1.is_empty() && old.0 == new.0 && old.1 != new.1
}

/// Asks the tray to prove the node. A closed `out` is not an error: the tray is gone.
fn write_check(out: &mut impl Write) {
    // No panic on a closed pipe: the release build aborts on a panic.
    let _ = writeln!(out, "check").and_then(|()| out.flush());
}

/// The navigation of the web view: true loads `url`. A foreign address goes to `browser`.
pub fn navigate(
    gate: &RefCell<Gate>,
    origin: Origin,
    current: Option<String>,
    url: &str,
    out: &mut impl Write,
    browser: impl FnOnce(&str),
) -> bool {
    if !nav::route(origin, url, browser) {
        return false;
    }
    let pass = gate.borrow_mut().decide(current.as_deref(), url);
    if !pass {
        write_check(out);
    }
    pass
}

/// A request for a new window: an own address waits for `proven`, a foreign one goes to `browser`.
pub fn new_window(
    gate: &RefCell<Gate>,
    origin: Origin,
    url: &str,
    out: &mut impl Write,
    browser: impl FnOnce(&str),
) {
    let inside = |url: &str| {
        gate.borrow_mut().ask(url);
        write_check(out);
    };
    nav::new_window(origin, url, inside, browser);
}

/// Runs a command of the tray. Returns true when the window must come up. No borrow of `gate` is live
/// during a call of `page`: the web view can ask for the decision inside that call.
pub fn run_command(gate: &RefCell<Gate>, origin: Origin, cmd: &Command, page: &impl Page) -> bool {
    if let Some(url) = cmd.address() {
        if !origin.allows(url) {
            log::about_url("refused address", url);
            return false;
        }
        let url = gate.borrow_mut().load(url);
        log::about_url("navigate", &url);
        perform(gate, page, &Step::Load(url));
    }
    if *cmd == Command::Proven {
        let current = page.url();
        let step = gate.borrow_mut().proven(current.as_deref());
        if let Some(step) = step {
            perform(gate, page, &step);
        }
    }
    cmd.shows()
}

fn perform(gate: &RefCell<Gate>, page: &impl Page, step: &Step) {
    let done = match step {
        Step::Reload => page.reload(),
        Step::Load(url) => page.load_url(url),
    };
    if !done {
        gate.borrow_mut().failed();
    }
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;
