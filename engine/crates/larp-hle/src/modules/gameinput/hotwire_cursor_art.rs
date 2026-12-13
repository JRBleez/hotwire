// Hotwire (hotwire-core): new file, not part of VODKA.
//
// Hotwire's own mouse pointer for the game's menus, drawn in code (plain std, so it
// is tested and previewed anywhere): a white arrow with a ring in the in-game menu
// colour, a dark hairline outside it and a soft shadow, anti-aliased.

/// The arrow, in a 32-unit box, tip at (1.5, 1.5).
const ARROW: [(f32, f32); 7] = [(1.5, 1.5), (1.5, 21.5), (6.3, 17.0), (9.8, 25.0), (13.2, 23.6), (9.8, 15.8), (16.2, 15.8)];

/// Where the tip lands in a `size` cursor (the hotspot).
pub fn hotspot(size: u32) -> (u32, u32) {
    let s = size as f32 / 32.0;
    ((ARROW[0].0 * s).floor() as u32, (ARROW[0].1 * s).floor() as u32)
}

fn inside(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut odd = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            odd = !odd;
        }
        j = i;
    }
    odd
}

fn edge_distance(poly: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let mut best = f32::MAX;
    for i in 0..poly.len() {
        let (ax, ay) = poly[i];
        let (bx, by) = poly[(i + 1) % poly.len()];
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let (px, py) = (ax + t * dx - x, ay + t * dy - y);
        best = best.min((px * px + py * py).sqrt());
    }
    best
}

/// Signed distance to the arrow's edge (negative inside), in box units.
fn signed(x: f32, y: f32) -> f32 {
    let d = edge_distance(&ARROW, x, y);
    if inside(&ARROW, x, y) { -d } else { d }
}

/// `src` over `dst`, both straight (not premultiplied) RGBA in 0..1.
fn over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let a = src[3] + dst[3] * (1.0 - src[3]);
    if a <= 0.0 {
        return [0.0; 4];
    }
    let mix = |s: f32, d: f32| (s * src[3] + d * dst[3] * (1.0 - src[3])) / a;
    [mix(src[0], dst[0]), mix(src[1], dst[1]), mix(src[2], dst[2]), a]
}

/// The pointer as `size` x `size` pixels, top row first, each `0xAARRGGBB`
/// (straight alpha, what a 32-bit Windows cursor takes). `accent` is `0xRRGGBB`.
pub fn pixels(size: u32, accent: u32) -> Vec<u32> {
    let unit = 32.0 / size as f32;
    let accent = [
        ((accent >> 16) & 0xff) as f32 / 255.0,
        ((accent >> 8) & 0xff) as f32 / 255.0,
        (accent & 0xff) as f32 / 255.0,
    ];
    const SS: u32 = 4;
    let mut out = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        for px in 0..size {
            // Each layer's coverage of this pixel, from SS x SS samples.
            let (mut shadow, mut hair, mut ring, mut fill) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) * unit;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) * unit;
                    let d = signed(x, y);
                    if d <= 2.4 {
                        hair += 1.0;
                    }
                    if d <= 1.6 {
                        ring += 1.0;
                    }
                    if d <= 0.0 {
                        fill += 1.0;
                    }
                    // A soft shadow down and to the right.
                    let ds = signed(x - 0.9, y - 1.4);
                    shadow += (1.0 - (ds - 1.0).max(0.0) / 2.5).clamp(0.0, 1.0);
                }
            }
            let n = (SS * SS) as f32;
            let mut c = [0.0f32; 4];
            c = over(c, [0.0, 0.0, 0.0, 0.30 * shadow / n]);
            c = over(c, [0.06, 0.06, 0.07, hair / n]);
            c = over(c, [accent[0], accent[1], accent[2], ring / n]);
            c = over(c, [1.0, 1.0, 1.0, fill / n]);
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
            out.push(byte(c[3]) << 24 | byte(c[0]) << 16 | byte(c[1]) << 8 | byte(c[2]));
        }
    }
    out
}

/// The in-game menu colour from `LARP_OVERLAY_THEME` (`...;accent=#rrggbb`), else Hotwire pink.
pub fn accent_from_theme(theme: Option<&str>) -> u32 {
    theme
        .and_then(|t| t.split(';').find_map(|part| part.trim().strip_prefix("accent=")))
        .and_then(|hex| u32::from_str_radix(hex.trim().trim_start_matches('#'), 16).ok())
        .filter(|v| *v <= 0xff_ffff)
        .unwrap_or(0xff4f9a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_is_the_hotspot_and_the_corners_are_clear() {
        for size in [32, 48, 64] {
            let p = pixels(size, 0xff4f9a);
            assert_eq!(p.len(), (size * size) as usize);
            let (hx, hy) = hotspot(size);
            assert!(hx <= 3 && hy <= 3);
            let at = |x: u32, y: u32| p[(y * size + x) as usize];
            assert_eq!(at(size - 1, 0) >> 24, 0, "top right is see-through");
            assert_eq!(at(0, size - 1) >> 24, 0, "bottom left is see-through");
            // Well inside the arrow: solid white.
            let s = size as f32 / 32.0;
            assert_eq!(at((4.0 * s) as u32, (12.0 * s) as u32), 0xffff_ffff);
        }
    }

    #[test]
    fn the_ring_takes_the_menu_colour() {
        assert_eq!(accent_from_theme(Some("default;accent=#3b82f6")), 0x3b82f6);
        assert_eq!(accent_from_theme(Some("neon;bg=#000000")), 0xff4f9a);
        assert_eq!(accent_from_theme(None), 0xff4f9a);
        let p = pixels(32, 0x3b82f6);
        assert!(p.iter().any(|&c| c == 0xff3b_82f6), "some pixels are the accent exactly");
    }
}
