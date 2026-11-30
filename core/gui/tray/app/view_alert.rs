//! The "request waiting" mark in the centre of the tray icon: an amber disc with a dark exclamation sign.
//!
//! What it does: `paint_alert` draws the mark over an RGBA raster (ring or solid circle) with 8×8
//! subsampling and alpha blending, the same way `view_disk::paint_disk` draws the speed disk; the mark
//! has the size of the largest speed disk, so it replaces the disk.
//! What it does not do: it does not decide when the mark is needed (`members_note::alert_wanted`) and does not
//! choose the base raster (`view_picture::picture_rgba`).
//! Links: called by `view_picture::picture_rgba` when the picture has `alert`.

use super::view_mark::{paint, Tone};

/// Disc color (amber) and mark color (dark brown); both read on a light and on a dark menu bar.
const DISC_RGB: [u8; 3] = [245, 166, 35];
const MARK_RGB: [u8; 3] = [40, 30, 20];

/// Disc radius, as the largest speed disk.
const DISC_RADIUS_PX: f64 = 9.0;
/// The bar: half width, top and bottom offsets from the centre (y grows down).
const BAR_HALF_WIDTH_PX: f64 = 1.5;
const BAR_TOP_PX: f64 = -6.0;
const BAR_BOTTOM_PX: f64 = 1.5;
/// The dot: radius and offset from the centre.
const DOT_RADIUS_PX: f64 = 1.6;
const DOT_OFFSET_PX: f64 = 5.0;

/// Draws the mark in the centre of `rgba` (`side×side`) over what is there; touches nothing outside the disc.
pub fn paint_alert(rgba: &mut [u8], side: u32) {
    paint(rgba, side, [MARK_RGB, DISC_RGB], tone_at);
}

/// The dark mark, the bare amber disc, or nothing outside the disc, at the point (px, py) in base pixels from the centre.
fn tone_at(px: f64, py: f64) -> Option<Tone> {
    if px.hypot(py) > DISC_RADIUS_PX {
        return None;
    }
    match on_mark(px, py) {
        true => Some(Tone::First),
        false => Some(Tone::Second),
    }
}

/// Whether the point (px, py), in base pixels from the centre, lies on the bar or on the dot.
fn on_mark(px: f64, py: f64) -> bool {
    let on_bar = px.abs() <= BAR_HALF_WIDTH_PX && (BAR_TOP_PX..=BAR_BOTTOM_PX).contains(&py);
    on_bar || px.hypot(py - DOT_OFFSET_PX) <= DOT_RADIUS_PX
}

#[cfg(test)]
#[path = "view_alert_tests.rs"]
mod tests;
