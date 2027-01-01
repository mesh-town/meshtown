//! `meshtown-window`: the window with the node page. The tray starts it and writes commands to its
//! standard input (see `command`); the window writes sign-in and check requests to its standard output (see
//! `request` and `gate`). The address from the input never goes through arguments or the
//! environment. An own-origin address that the page sends to the browser does go to the browser as an
//! argument, like the `open_url` call of the tray.
//!
//! Exit codes: 0 — the user closed the window or the input ended; 2 — the first line is not `open`
//! with a loopback address; 3 — the web view cannot start.
//!
//! - `browser` — opens a link in the system browser
//! - `gate` — the load rule: a page of the node loads only after `proven`
//! - `log` — journal lines on standard error, without the query of an address
//! - `menu` — the application menu on macOS, for the edit keys
//! - `nav` — the navigation rule: only the first loopback origin stays
//! - `request` — the message of the page that asks the tray for a sign-in
#![cfg_attr(windows, windows_subsystem = "windows")]

mod browser;
mod command;
mod gate;
mod log;
#[cfg(target_os = "macos")]
mod menu;
mod nav;
mod request;
mod window;

use std::io::BufRead;
use std::process::exit;

use command::Command;
use nav::Origin;

const EXIT_BAD_START: i32 = 2;

fn main() {
    let (origin, url) = first_command();
    window::run(origin, url)
}

/// Reads the first line. It must be `open <loopback address>`; the port of that address is the only
/// port the window may show.
fn first_command() -> (Origin, String) {
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line);
    if read.map(|n| n == 0).unwrap_or(true) {
        log::line("no input");
        exit(EXIT_BAD_START);
    }
    let parsed = command::parse(&line);
    let origin = parsed.as_ref().ok().and_then(Origin::from_first_command);
    match (parsed, origin) {
        (Ok(Command::Open(url)), Some(origin)) => {
            log::about_url("start", &url);
            (origin, url)
        }
        _ => {
            log::line("the first line is not `open` with a loopback address");
            exit(EXIT_BAD_START)
        }
    }
}
