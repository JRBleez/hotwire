//! Hotwire: depth bias for the console's 16-bit depth.
//!
//! The title draws some depth (local light shadow maps among them) into 16-bit depth with
//! stencil, a format the PC doesn't have, so 24-bit depth stands in for it (`pc_format`).
//! A pipeline's constant depth bias counts steps of the depth format: one 16-bit step is
//! 2^24 / 2^16 = 256 steps of 24-bit depth. Passed on unchanged, the bias is 256 times too
//! small, and surfaces shadow themselves: ripples and acne in headlight and lamp shadows.
//! The slope-scaled bias and the clamp don't depend on the format and stay as they are.
//!
//! Adapted from larp-more-better v0.8.1 (`D16_S8` depth-bias scaling, found by Beer),
//! GPL-3.0-or-later. `HOTWIRE_D16_BIAS=0` (or larp-more-better's `LARP_D16_BIAS=0`) turns it off.

use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::D3D12_RASTERIZER_DESC;

/// The console's 16-bit depth with 8-bit stencil, as the title names it.
pub(crate) const TITLE_D16_S8: u32 = 118;

/// 24-bit steps in one 16-bit step.
const STEPS: i32 = 1 << (24 - 16);

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let off = |name: &str| {
            std::env::var(name).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false"))
        };
        let on = !off("HOTWIRE_D16_BIAS") && !off("LARP_D16_BIAS");
        tracing::info!(on, "hotwire: 16-bit depth bias carried over to the 24-bit stand-in");
        on
    })
}

/// A title bias in 16-bit steps, in 24-bit steps.
pub(crate) fn scaled(bias: i32) -> i32 {
    bias.saturating_mul(STEPS)
}

/// Whether a pipeline's bias changes: 16-bit depth, a bias, and the fix on.
pub(crate) fn scales(title_d16: bool, bias: i32) -> bool {
    title_d16 && bias != 0 && on()
}

pub(crate) fn host_rasterizer(mut raster: D3D12_RASTERIZER_DESC, title_d16: bool) -> D3D12_RASTERIZER_DESC {
    if scales(title_d16, raster.DepthBias) {
        raster.DepthBias = scaled(raster.DepthBias);
    }
    raster
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_16_bit_bias_step_is_256_steps_of_24_bit_depth() {
        assert_eq!(scaled(0), 0);
        assert_eq!(scaled(2), 512);
        assert_eq!(scaled(-4), -1024);
        assert_eq!(scaled(i32::MAX), i32::MAX);
    }

    #[test]
    fn only_16_bit_depth_with_a_bias_changes() {
        let raster = D3D12_RASTERIZER_DESC { DepthBias: 3, SlopeScaledDepthBias: 1.5, DepthBiasClamp: 0.01, ..Default::default() };
        let host = host_rasterizer(raster, true);
        assert_eq!(host.DepthBias, 768);
        assert_eq!(host.SlopeScaledDepthBias, 1.5);
        assert_eq!(host.DepthBiasClamp, 0.01);
        assert_eq!(host_rasterizer(raster, false).DepthBias, 3);
        assert!(!scales(true, 0));
    }
}
