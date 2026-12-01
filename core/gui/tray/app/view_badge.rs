//! The "this computer is an overloaded exit" dot in the centre of the tray icon: an orange disc with a dark rim.
//!
//! What it does: `paint_badge` draws the dot over an RGBA raster that already has the ring with 8×8 subsampling
//! and alpha blending, the same way `view_alert::paint_alert` draws its disc; it takes the centre, where the speed
//! disk would be.
//! What it does not do: it does not decide when the dot is needed (`Ring::badge`, set from `exit.load.overloaded` of
//! all visible networks) and does not draw without a ring (`view_picture::icon_picture` gates that).
//! Links: called by `view_picture::picture_rgba` when the picture has `badge`.

use super::view_mark::{paint, Tone};

/// Dot colour (orange) and rim colour (dark brown): the rim keeps the dot readable on a light menu bar.
const DOT_RGB: [u8; 3] = [255, 180, 0];
const RIM_RGB: [u8; 3] = [40, 30, 20];

/// The outer radius in base pixels (as the largest speed disk); the rim is the outer 1 px.
const RADIUS_PX: f64 = 9.0;
const RIM_PX: f64 = 1.0;

/// Draws the dot in the centre of `rgba` (`side×side`) over what is there; touches nothing outside it.
pub fn paint_badge(rgba: &mut [u8], side: u32) {
    paint(rgba, side, [RIM_RGB, DOT_RGB], tone_at);
}

/// The rim, the orange body, or nothing outside the dot, at the point (px, py) in base pixels from the centre.
fn tone_at(px: f64, py: f64) -> Option<Tone> {
    let dist = px.hypot(py);
    if dist > RADIUS_PX {
        return None;
    }
    match dist > RADIUS_PX - RIM_PX {
        true => Some(Tone::First),
        false => Some(Tone::Second),
    }
}

#[cfg(test)]
#[path = "view_badge_tests.rs"]
mod tests;
