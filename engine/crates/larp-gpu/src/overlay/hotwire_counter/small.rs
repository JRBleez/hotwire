// Hotwire: adapted from LarpCity (github.com/larpcity/larp, GPL-3.0-or-later),
// crates/larp-gpu/src/overlay/painted/small.rs. Changed: Hotwire's layout (label then number,
// dividers between) and the colours and size from the counter's settings.
//! The small F9 counter: one line, `FPS 30 | FG 120 | ms 33.3 | 1% 29` (the frame rate, with frame
//! generation the rate shown, then unless hidden the frame time and the 1 % low).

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
/// 1 % low show, and the colours of the numbers, the labels and the dividers between them.
pub(super) struct Style {
    pub size: f32,
    pub detail: bool,
    pub figures: [u8; 3],
    pub labels: [u8; 3],
    pub dividers: [u8; 3],
}

/// What a piece of the line is: a label, a number or a divider.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Piece {
    Label,
    Figure,
    Divider,
}

/// The line's pieces for `s`, in order: `FPS 30 | FG 120 | ms 33.3 | 1% 29` (the FG part only with
/// frame generation, the frame time and the 1 % low only with `detail`).
fn pieces(s: &Snapshot, detail: bool) -> Vec<(String, Piece)> {
    let mut parts: Vec<(&str, String)> = vec![("FPS", format!("{:.0}", s.fps))];
    if s.generated {
        parts.push(("FG", format!("{:.0}", s.screen_fps)));
    }
    if detail {
        parts.push(("ms", format!("{:.1}", s.frame_ms)));
        if s.counted {
            parts.push(("1%", format!("{:.0}", s.low1_fps)));
        }
    }
    let mut out = Vec::new();
    for (i, (label, figure)) in parts.into_iter().enumerate() {
        if i > 0 {
            out.push(("|".to_owned(), Piece::Divider));
        }
        out.push((label.to_owned(), Piece::Label));
        out.push((figure, Piece::Figure));
    }
    out
}

/// The line for `s` on a screen `height` high.
pub(super) fn paint(s: &Snapshot, height: u32, style: &Style) -> Canvas {
    let k = scale(height) * style.size;
    let parts = pieces(s, style.detail);
    let size = 18.0;
    let pad = 14.0;
    // Drawn on a wide picture first, then cut to what it took: the same room at both ends.
    let h = ((16.0 + 18.0) * k).ceil() as u32;
    let mut c = Canvas::new((1400.0 * k).ceil() as u32, h);
    c.k = k;
    let mut x = pad;
    let mut before: Option<Piece> = None;
    for (t, piece) in &parts {
        // A little room between a label and its number, more around a divider.
        x += match (before, piece) {
            (None, _) => 0.0,
            (Some(Piece::Divider), _) | (_, Piece::Divider) => 10.0,
            _ => 6.0,
        };
        before = Some(*piece);
        let (weight, colour) = match piece {
            Piece::Figure => (600, style.figures),
            Piece::Label => (400, style.labels),
            Piece::Divider => (300, style.dividers),
        };
        // (Each text's middle on the box's: the figures are drawn larger than the size asked,
        // `canvas::FIGURES`, and Bahnschrift sits a little lower in its cell.)
        let (drawn, lift) = if weight >= 600 { (size * FIGURES, 1.5) } else { (size, 0.0) };
        let mid = (8.0 + 9.0) - lift;
        x += c.text(x * k, (mid - drawn * 0.62) * k, size * k, weight, colour, 1.0, Align::Left, t) / k;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(generated: bool, counted: bool) -> Snapshot {
        Snapshot { fps: 30.0, frame_ms: 33.33, low1_fps: 29.2, generated, screen_fps: 120.0, counted, height: 1080 }
    }

    fn text(parts: &[(String, Piece)]) -> String {
        parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_line_reads_label_then_number_with_dividers() {
        assert_eq!(text(&pieces(&snapshot(true, true), true)), "FPS 30 | FG 120 | ms 33.3 | 1% 29");
        assert_eq!(text(&pieces(&snapshot(false, true), true)), "FPS 30 | ms 33.3 | 1% 29");
        assert_eq!(text(&pieces(&snapshot(true, false), true)), "FPS 30 | FG 120 | ms 33.3");
        assert_eq!(text(&pieces(&snapshot(true, true), false)), "FPS 30 | FG 120");
        let kinds: Vec<Piece> = pieces(&snapshot(false, true), true).iter().map(|p| p.1).collect();
        assert_eq!(
            kinds,
            [Piece::Label, Piece::Figure, Piece::Divider, Piece::Label, Piece::Figure, Piece::Divider, Piece::Label, Piece::Figure]
        );
    }
}
