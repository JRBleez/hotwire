// Hotwire: adapted from LarpCity (github.com/larpcity/larp, GPL-3.0-or-later),
// crates/larp-gpu/src/overlay/painted/small.rs. Changed: the colours and the size come from the
// counter's settings (`super::look`).
//! The small F9 counter: one line, the frame rate (and with frame generation the rate shown),
//! then unless hidden the frame time and the 1 % low.

use super::Snapshot;
use super::canvas::{Align, Canvas, FIGURES};

/// The reference's height: layouts are drawn for a screen of this many pixels and scaled to the
/// screen's own.
const REF_H: f32 = 941.0;

/// Reference units to pixels for a screen `height` high.
fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.5)
}

/// What a line is drawn with: the size (1 = the reference's), whether the frame time and the
/// 1 % low show, and the colours of figures and labels.
pub(super) struct Style {
    pub size: f32,
    pub detail: bool,
    pub figures: [u8; 3],
    pub labels: [u8; 3],
}

/// The line for `s` on a screen `height` high.
pub(super) fn paint(s: &Snapshot, height: u32, style: &Style) -> Canvas {
    let k = scale(height) * style.size;
    let mut parts: Vec<(String, i32, [u8; 3])> =
        vec![(format!("{:.0}", s.fps), 600, style.figures), ("FPS".into(), 400, style.labels)];
    if s.generated {
        parts.push(("FG".into(), 400, style.labels));
        parts.push((format!("{:.0}", s.screen_fps), 600, style.figures));
    }
    if style.detail {
        parts.push((format!("{:.1}", s.frame_ms), 600, style.figures));
        parts.push(("ms".into(), 400, style.labels));
        if s.counted {
            parts.push(("1%".into(), 400, style.labels));
            parts.push((format!("{:.0}", s.low1_fps), 600, style.figures));
        }
    }
    let size = 18.0;
    let pad = 14.0;
    let gaps: Vec<f32> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                0.0
            } else if p.1 == 600 && parts[i - 1].1 == 400 && parts[i - 1].0 != "FG" && parts[i - 1].0 != "1%" {
                14.0
            } else {
                6.0
            }
        })
        .collect();
    // Drawn on a wide picture first, then cut to what it took: the same room at both ends.
    let h = ((16.0 + 18.0) * k).ceil() as u32;
    let mut c = Canvas::new((1400.0 * k).ceil() as u32, h);
    c.k = k;
    let mut x = pad;
    for (i, (t, weight, colour)) in parts.iter().enumerate() {
        x += gaps[i];
        // (Each text's middle on the box's: the figures are drawn larger than the size asked,
        // `canvas::FIGURES`, and Bahnschrift sits a little lower in its cell.)
        let (drawn, lift) = if *weight >= 600 { (size * FIGURES, 1.5) } else { (size, 0.0) };
        let mid = (8.0 + 9.0) - lift;
        x += c.text(x * k, (mid - drawn * 0.62) * k, size * k, *weight, *colour, 1.0, Align::Left, t) / k;
    }
    let w = (((x + pad) * k).ceil() as u32).min(c.w);
    let mut out = Canvas::new(w, h);
    out.k = k;
    for row in 0..h {
        let from = (row * c.w * 4) as usize;
        let to = (row * w * 4) as usize;
        out.px[to..to + (w * 4) as usize].copy_from_slice(&c.px[from..from + (w * 4) as usize]);
    }
    out
}
