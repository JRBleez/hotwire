//! Fast Lighting, a quick look at PengVIn's shortcuts (joshdude, GPL-3.0,
//! <https://git.gtahub.st/joshdude/PengVIn>, `fast_lighting`). Off unless
//! `HOTWIRE_FAST_LIGHTING` asks for it:
//! - `rays`: the rays of indirect light end after 20 m, of reflections after
//!   40 m and of the light on transparent things after 14 m
//!   (`shaders/fast-lighting`, chosen in `crate::shader_replace`);
//! - `shading`: glass, smoke, particles and the like are shaded once per 2x2
//!   pixels (`crate::pipeline` says which pipelines, `crate::draw` sets it);
//! - `1`: both.
//!
//! To take it out again: this file, `shaders/fast-lighting`, `apps/larp/src/fast_rays.rs`,
//! and what names them.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Parts {
    rays: bool,
    shading: bool,
}

fn parts(asked: Option<&str>) -> Parts {
    match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "on" | "true") => Parts { rays: true, shading: true },
        Some("rays") => Parts { rays: true, shading: false },
        Some("shading") => Parts { rays: false, shading: true },
        _ => Parts::default(),
    }
}

fn on() -> Parts {
    static ON: OnceLock<Parts> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("HOTWIRE_FAST_LIGHTING").ok();
        let parts = parts(asked.as_deref());
        if asked.is_some() {
            tracing::info!(?asked, rays = parts.rays, shading = parts.shading, "fast lighting (HOTWIRE_FAST_LIGHTING)");
        }
        parts
    })
}

/// Whether rays end early.
pub(crate) fn rays() -> bool {
    on().rays
}

/// Whether [`coarse`] pipelines are shaded per 2x2 pixels.
pub(crate) fn shading() -> bool {
    on().shading
}

/// Whether draws of a pipeline are shaded per 2x2 pixels: one sample, a depth
/// buffer, one or two colour targets and the first in half floats. The G-buffer
/// has more targets; the light of solid surfaces (`VS_TiledLighting_*`) is
/// drawn into the same kind of target and stays at full rate.
pub(crate) fn coarse<'a>(
    targets: u32, first: u32, depth: bool, samples: u32, mask: u32, mut containers: impl Iterator<Item = &'a [u8]>,
) -> bool {
    /// `DXGI_FORMAT_R16G16B16A16_FLOAT`.
    const HALF_FLOATS: u32 = 10;
    const SOLID: &[u8] = b"VS_TiledLighting_";
    matches!(targets, 1 | 2)
        && first == HALF_FLOATS
        && depth
        && samples <= 1
        && mask == u32::MAX
        && !containers.any(|c| c.windows(SOLID.len()).any(|w| w == SOLID))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_alone_or_both_and_off_by_default() {
        let of = |v| {
            let p = parts(v);
            (p.rays, p.shading)
        };
        for off in [None, Some(""), Some("0"), Some("off"), Some("2")] {
            assert_eq!(of(off), (false, false), "{off:?}");
        }
        assert_eq!(of(Some("1")), (true, true));
        assert_eq!(of(Some(" Rays ")), (true, false));
        assert_eq!(of(Some("shading")), (false, true));
    }

    #[test]
    fn only_what_is_drawn_over_the_lit_picture_is_coarse() {
        let of = |targets, first, depth, samples, mask, name: &[u8]| {
            coarse(targets, first, depth, samples, mask, [&b"..."[..], name].into_iter())
        };
        let glass = b"\0VS_Glass_0123_Wrapped\0";
        assert!(of(1, 10, true, 1, u32::MAX, glass));
        assert!(of(2, 10, true, 1, u32::MAX, glass));
        assert!(!of(0, 10, true, 1, u32::MAX, glass));
        assert!(!of(3, 10, true, 1, u32::MAX, glass));
        assert!(!of(1, 28, true, 1, u32::MAX, glass));
        assert!(!of(1, 10, false, 1, u32::MAX, glass));
        assert!(!of(1, 10, true, 4, u32::MAX, glass));
        assert!(!of(1, 10, true, 1, 1, glass));
        assert!(!of(1, 10, true, 1, u32::MAX, b"\0VS_TiledLighting_6ab2dd90_Wrapped\0"));
    }
}
