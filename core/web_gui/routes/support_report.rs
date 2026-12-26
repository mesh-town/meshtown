//! `/api/support-report`: one text file for whoever helps the user: version, state and log, without keys or invites.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::{Extension, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use tokio::sync::mpsc;

use super::log::line_text;
use super::state::full_state;
use super::support_log::{log_files, log_parts, parts_body};
use super::support_redact::redact;
use crate::member_log::frame::END_LINE;
use crate::node::output::NET_NAME;
use crate::web_gui::http::{json_err, ConnInfo};
use crate::web_gui::{App, LogPage};

/// The program version as `--version` prints it: the package version and the short commit hash.
const VERSION: &str = env!("MESHTOWN_BUILD_VERSION");

/// `YYYY-MM-DD HH:MM:SS UTC` of a Unix time (civil-from-days, proleptic Gregorian).
fn utc_text(unix: u64) -> String {
    let (days, rem) = ((unix / 86_400) as i64, unix % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let (h, m, s) = (rem / 3_600, rem % 3_600 / 60, rem % 60);
    format!("{year:04}-{month:02}-{day:02} {h:02}:{m:02}:{s:02} UTC")
}

fn header_section(state: &Value, boot_id: &str, now_unix: u64) -> String {
    let uptime = state["node"]["uptime_sec"].as_u64().unwrap_or(0);
    format!(
        "== {NET_NAME} support report ==\nversion: {VERSION}\nos: {} {}\nuptime_sec: {uptime}\nboot_id: {boot_id}\ncreated: {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        utc_text(now_unix),
    )
}

/// The report up to the lines of the log, before masking.
fn head_text(state: &Value, boot_id: &str, now_unix: u64) -> String {
    let state_text = serde_json::to_string_pretty(state).unwrap_or_default();
    let head = header_section(state, boot_id, now_unix);
    format!("{head}\n== State ==\n{state_text}\n\n== Log ==\n")
}

/// The log comes from the files of the node. Without them it comes from the lines in memory. The last line says
/// that the report is whole.
fn body_parts(app: &App, head: String, page: &LogPage) -> mpsc::Receiver<String> {
    let token = app.shared.token();
    let files = app.token_dir.as_deref().map(log_files).unwrap_or_default();
    let end = format!("{END_LINE}\n");
    if files.is_empty() {
        let log: String = page.lines.iter().map(line_text).collect();
        return one_part(redact(&(head + &log), &token) + &end);
    }
    log_parts(redact(&head, &token), files, token, end)
}

fn one_part(text: String) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel(1);
    // The channel is new and has room for this one part.
    let _ = tx.try_send(text);
    rx
}

/// A support report: the boot id of the node and the text in parts.
pub(crate) struct ReportParts {
    pub(crate) boot_id: String,
    pub(crate) parts: mpsc::Receiver<String>,
}

/// The report of the main network: the header, the state and the log. `None` — there is no state.
pub(crate) async fn report_parts(app: &App, conn: Option<&ConnInfo>) -> Option<ReportParts> {
    let slot = app.host.main_slot();
    let state = full_state(app, &slot, conn).await?;
    let page = slot.node.log_after(0, usize::MAX, None);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let parts = body_parts(app, head_text(&state, &page.boot_id, now), &page);
    Some(ReportParts {
        boot_id: page.boot_id,
        parts,
    })
}

pub(super) async fn support_report_handler(
    State(app): State<Arc<App>>,
    conn: Option<Extension<ConnInfo>>,
) -> Response {
    let conn = conn.map(|Extension(c)| c);
    let Some(report) = report_parts(&app, conn.as_ref()).await else {
        return json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            &format!("internal {NET_NAME} error"),
        );
    };
    let filename = format!("meshtown-report-{}.txt", report.boot_id);
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));
    let plain = HeaderValue::from_static("text/plain; charset=utf-8");
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, plain),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        parts_body(report.parts),
    )
        .into_response()
}

#[cfg(test)]
#[path = "support_report_tests.rs"]
mod tests;
