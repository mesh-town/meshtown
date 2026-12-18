//! The shared painter of the two-colour marks in the centre of the tray icon (`view_alert`, `view_badge`).
//!
//! What it does: for every pixel counts, on an 8×8 subsampling grid, the points on the first and on the second
//! colour of the mark and blends the result over the raster (RGBA, not premultiplied).
//! What it does not do: it does not know the shapes; the caller says which colour a point has.

/// Subsampling along each pixel axis (8×8 points).
const SUBSAMPLES: u32 = 8;
/// The raster side for which the sizes of the marks are defined.
const BASE_SIDE_PX: f64 = 36.0;

/// Which colour of the mark a point has.
pub(super) enum Tone {
    First,
    Second,
}

/// Draws the mark over `rgba` (`side×side`). `tone` gets a point in base pixels from the centre (y grows down)
/// and answers `None` when the point is outside the mark; pixels with no point on the mark are left alone.
pub(super) fn paint(
    rgba: &mut [u8],
    side: u32,
    colors: [[u8; 3]; 2],
    tone: impl Fn(f64, f64) -> Option<Tone>,
) {
    let scale = f64::from(side) / BASE_SIDE_PX;
    let center = f64::from(side) / 2.0;
    for y in 0..side {
        for x in 0..side {
            let hits = sample_hits(x, y, center, scale, &tone);
            let at = ((y * side + x) * 4) as usize;
            blend(&mut rgba[at..at + 4], hits, colors);
        }
    }
}

/// The number of subsampling points of a pixel on the first and on the second colour.
fn sample_hits(
    x: u32,
    y: u32,
    center: f64,
    scale: f64,
    tone: &impl Fn(f64, f64) -> Option<Tone>,
) -> (u32, u32) {
    (0..SUBSAMPLES * SUBSAMPLES).fold((0, 0), |(first, second), i| {
        let at = |n: u32, v: u32| {
            (f64::from(v) + (f64::from(n) + 0.5) / f64::from(SUBSAMPLES) - center) / scale
        };
        match tone(at(i % SUBSAMPLES, x), at(i / SUBSAMPLES, y)) {
            Some(Tone::First) => (first + 1, second),
            Some(Tone::Second) => (first, second + 1),
            None => (first, second),
        }
    })
}

/// Blends the coverage over the pixel `dst` (RGBA, not premultiplied).
fn blend(dst: &mut [u8], (first, second): (u32, u32), colors: [[u8; 3]; 2]) {
    let hits = first + second;
    if hits == 0 {
        return;
    }
    let cover = f64::from(hits) / f64::from(SUBSAMPLES * SUBSAMPLES);
    let below = f64::from(dst[3]) / 255.0 * (1.0 - cover);
    let alpha = cover + below;
    for c in 0..3 {
        let top = (f64::from(first) * f64::from(colors[0][c])
            + f64::from(second) * f64::from(colors[1][c]))
            / f64::from(hits);
        dst[c] = ((top * cover + f64::from(dst[c]) * below) / alpha).round() as u8;
    }
    dst[3] = (alpha * 255.0).round() as u8;
}
