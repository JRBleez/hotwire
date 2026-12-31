//! Hotwire: recommended settings for the PC Hotwire runs on (Tools → Recommended for this PC).
//!
//! Reads the graphics card, its video memory, the RAM and the processor, and lists the
//! settings that ask more of the card than it has: the console profile, texture detail,
//! frame generation, the memory-hungry extras, the resolution and the memory budgets.
//! Settings copied from a bigger card (a 16 GB card's onto a 12 GB one) are the case it is
//! for. Nothing changes until the player applies it.

use serde::Serialize;

use crate::config::LaunchOptions;
use crate::settings::Values;

/// The PC, as the recommendations see it.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    pub gpu: String,
    pub vram_gb: f64,
    pub ram_gb: f64,
    pub cpu: String,
    pub threads: usize,
    /// An NVIDIA card.
    pub nvidia: bool,
    /// An Intel card.
    pub intel: bool,
    /// The RTX series (20, 30, 40, 50) read from the card's name.
    pub rtx: Option<u32>,
}

impl Machine {
    /// DLSS frame generation needs an RTX 40 or 50.
    fn dlss_frame_gen(&self) -> bool {
        self.nvidia && self.rtx.is_some_and(|s| s >= 40)
    }

    /// DLSS 3x and 4x (multi frame generation) need an RTX 50.
    fn dlss_multi_frame_gen(&self) -> bool {
        self.nvidia && self.rtx.is_some_and(|s| s >= 50)
    }
}

/// One recommended change: a game setting (settings.ini) or a launch option.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// `setting` (settings.ini), `launch` (the launcher's launch options) or `picture` (a
    /// picture level, `picture.rs`: `to` is its id).
    pub place: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    /// What it is now and what it becomes, as stored (`default` and an empty launch value
    /// mean the game's or the engine's own).
    pub from: String,
    pub to: String,
    pub why: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tuning {
    pub machine: Machine,
    /// The class of card the recommendations are for, e.g. "12 GB card".
    pub tier: String,
    pub changes: Vec<Change>,
    /// Things no setting fixes (too little RAM).
    pub notes: Vec<String>,
}

/// The RTX series in a card's name: "NVIDIA GeForce RTX 4070" → 40.
fn rtx_series(name: &str) -> Option<u32> {
    let upper = name.to_ascii_uppercase();
    let rest = &upper[upper.find("RTX")? + 3..];
    let digits: String = rest.trim_start().chars().take_while(char::is_ascii_digit).collect();
    (digits.len() == 4).then(|| digits[..2].parse().ok()).flatten()
}

fn cpu_name() -> String {
    crate::pcsetup::reg_value(r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default()
}

/// The PC Hotwire runs on.
pub fn machine() -> Machine {
    let facts = crate::pcsetup::facts();
    Machine {
        rtx: rtx_series(&facts.gpu),
        nvidia: facts.vendor == 0x10de,
        intel: facts.vendor == 0x8086,
        gpu: facts.gpu,
        vram_gb: facts.vram_gb,
        ram_gb: facts.ram_gb,
        cpu: cpu_name(),
        threads: std::thread::available_parallelism().map_or(0, |n| n.get()),
    }
}

fn tier(vram_gb: f64) -> String {
    match vram_gb {
        v if v <= 0.0 => "card not read".into(),
        v if v >= 15.0 => "16 GB or more".into(),
        v => format!("{:.0} GB card", v.round()),
    }
}

/// The recommended changes for `m`, from the game settings `values`, the launch options and
/// the screen the game plays on (`screen`, with the offered `resolutions`).
pub fn plan(m: &Machine, values: &Values, launch: &LaunchOptions, screen: Option<(u32, u32)>, resolutions: &[(u32, u32)]) -> Tuning {
    let mut changes = Vec::new();
    let mut notes = Vec::new();
    let vram = m.vram_gb;
    let vram_mb = (vram * 1024.0) as u64;
    let gb = vram.round();
    let cur = |k: &str| values.get(k).map_or("default", String::as_str).to_owned();
    let mut set = |key: &'static str, label: &'static str, from: String, to: &str, why: String| {
        changes.push(Change { place: "setting", key, label, from, to: to.to_owned(), why });
    };

    let mut picture = None;
    if vram > 0.0 {
        // Texture detail: the biggest share of video memory.
        let texture = cur("texture_detail");
        let (want, why) = if vram >= 15.0 {
            ("full", format!("{gb} GB is enough for full-detail textures."))
        } else if vram >= 11.0 {
            ("1 level down", format!("Full-detail textures with the Series X profile fill a {gb} GB card; one level down takes about three quarters off the nearest textures' memory and looks close to full."))
        } else if vram >= 7.0 {
            ("default", format!("The Series S profile already sizes textures for a {gb} GB card."))
        } else {
            ("2 levels down", format!("Fixes textures staying black or blurry on a {gb} GB card."))
        };
        let same = texture == want || (matches!(want, "full" | "default") && matches!(texture.as_str(), "full" | "default"));
        if !same {
            set("texture_detail", "Texture detail", texture, want, why);
        }

        // Frame generation: about a gigabyte of video memory, and DLSS needs an RTX 40 / 50.
        let fg = cur("frame_generation");
        if !matches!(fg.as_str(), "off" | "default") {
            let generator = cur("frame_generator");
            let dlss = matches!(generator.as_str(), "dlss" | "default");
            if vram < 10.0 {
                set("frame_generation", "Frame generation", fg, "off", format!("Generated frames take about 1 GB of video memory a {gb} GB card doesn't have spare."));
            } else {
                if dlss && !m.dlss_frame_gen() {
                    set(
                        "frame_generator",
                        "Frame generator",
                        generator,
                        "fsr",
                        "DLSS frame generation needs an RTX 40 or 50 card; FSR works on any card.".into(),
                    );
                } else if dlss && matches!(fg.as_str(), "3x" | "4x") && !m.dlss_multi_frame_gen() {
                    set("frame_generation", "Frame generation", fg, "2x", "DLSS 3x and 4x need an RTX 50 card; RTX 40 does 2x.".into());
                }
            }
        }

        // Picture level: Sharp spends video memory (not GPU time) on texture detail, so 12 GB
        // cards and up get it; smaller cards are better at the console's own.
        let level = crate::picture::current(values);
        let label = |id: Option<&str>| id.map_or("Custom", crate::picture::label).to_owned();
        if vram >= 11.0 && level == Some("console") {
            picture = Some(Change {
                place: "picture",
                key: "picture",
                label: "Picture",
                from: label(level),
                to: "sharp".into(),
                why: format!("Sharper textures on people, cars, props and signs at the same frame rate, using some of this {gb} GB card's spare video memory."),
            });
        } else if vram < 11.0 && matches!(level, Some("sharp" | "pro")) {
            picture = Some(Change {
                place: "picture",
                key: "picture",
                label: "Picture",
                from: label(level),
                to: "console".into(),
                why: format!("Sharp and Pro need more video memory than a {gb} GB card has spare."),
            });
        }

        // The extras that cost the most memory and GPU time, for 16 GB cards.
        if vram < 15.0 {
            for (key, label, what) in [
                ("full_reflections", "Full-detail reflections", "Full-detail reflections"),
                ("raw_reflections", "Raw reflections", "Raw reflections"),
                ("neural_rendering", "Neural Rendering (DLSS 5)", "Neural Rendering"),
            ] {
                let now = cur(key);
                if now == "on" {
                    set(key, label, now, "off", format!("{what} costs video memory and GPU time a {gb} GB card is better without."));
                }
            }
        }
    }

    changes.extend(picture);
    let console = if vram >= 11.0 { "series-x" } else { "series-s" };
    let console_after = if vram > 0.0 { console } else { launch.console.as_str() };
    let mut launch_change = |key: &'static str, label: &'static str, from: String, to: String, why: String| {
        changes.push(Change { place: "launch", key, label, from, to, why });
    };

    if vram > 0.0 {
        if launch.console != console {
            let why = if console == "series-x" {
                format!("A {gb} GB card has room for the Series X profile's larger textures and buffers.")
            } else {
                format!("The Series X profile needs more than {gb} GB; Series S is sized for it.")
            };
            launch_change("console", "Console profile", launch.console.clone(), console.into(), why);
        }
        // Budgets copied from a bigger card: back to what the engine reads from this one.
        if let Some(mb) = launch.card_budget.filter(|&mb| mb > vram_mb.saturating_sub(512)) {
            launch_change(
                "cardBudget",
                "Video memory budget",
                format!("{mb} MB"),
                String::new(),
                format!("Set to {mb} MB, more than this {gb} GB card has: Auto plans for what Windows reports."),
            );
        }
        if let Some(mb) = launch.stream_budget.filter(|&mb| mb > vram_mb / 2) {
            launch_change(
                "streamBudget",
                "Streaming budget",
                format!("{mb} MB"),
                String::new(),
                format!("{mb} MB of streamed textures and geometry is too much for a {gb} GB card: Auto uses the console profile's own."),
            );
        }
    }

    // A resolution bigger than the screen costs memory for no sharper picture.
    if let Some(screen) = screen {
        let output = crate::displays::game_output(&launch.resolution, console_after);
        if let crate::displays::Fit::Larger(best) = crate::displays::compare(output, screen, resolutions) {
            launch_change(
                "resolution",
                "Resolution",
                format!("{}x{}", output.0, output.1),
                format!("{}x{}", best.0, best.1),
                format!("Bigger than your {}×{} screen: the extra pixels cost video memory and GPU time without a sharper picture.", screen.0, screen.1),
            );
        }
    }

    if m.ram_gb > 0.0 && m.ram_gb < 15.0 {
        notes.push(format!("{:.0} GB of RAM: the game wants 16 GB or more. Keep the pagefile System Managed and close other apps while playing.", m.ram_gb));
    }
    if vram <= 0.0 {
        notes.push("The graphics card could not be read, so only the resolution is checked.".into());
    }

    Tuning { machine: m.clone(), tier: tier(vram), changes, notes }
}

/// The recommendations for this PC now.
pub fn for_this_pc(values: &Values, launch: &LaunchOptions) -> Tuning {
    use crate::displays::{game_screen, parse_size};
    let displays = crate::displays::detect();
    let screen = game_screen(&displays).map(|d| (d.width, d.height));
    let resolutions: Vec<(u32, u32)> = crate::settings::SETTINGS
        .iter()
        .find(|def| def.key == "resolution")
        .map(|def| def.choices.iter().filter_map(|c| parse_size(c.text)).collect())
        .unwrap_or_default();
    plan(&machine(), values, launch, screen, &resolutions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, vram_gb: f64) -> Machine {
        Machine { gpu: name.into(), vram_gb, ram_gb: 32.0, cpu: "Intel(R) Core(TM) i5-13500".into(), threads: 20, nvidia: true, intel: false, rtx: rtx_series(name) }
    }

    fn values(pairs: &[(&str, &str)]) -> Values {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    fn launch(console: &str) -> LaunchOptions {
        LaunchOptions { console: console.into(), resolution: "2560x1440".into(), ..LaunchOptions::default() }
    }

    const SIZES: &[(u32, u32)] = &[(1920, 1080), (2560, 1440), (3840, 2160)];

    #[test]
    fn reads_the_rtx_series_from_the_name() {
        assert_eq!(rtx_series("NVIDIA GeForce RTX 4070"), Some(40));
        assert_eq!(rtx_series("NVIDIA GeForce RTX 4070 Ti SUPER"), Some(40));
        assert_eq!(rtx_series("NVIDIA GeForce RTX 5090"), Some(50));
        assert_eq!(rtx_series("NVIDIA GeForce RTX 3060"), Some(30));
        assert_eq!(rtx_series("NVIDIA GeForce GTX 1080"), None);
        assert_eq!(rtx_series("AMD Radeon RX 7800 XT"), None);
    }

    #[test]
    fn a_16_gb_cards_settings_on_a_12_gb_4070_bring_the_textures_down_and_reset_the_budgets() {
        let m = card("NVIDIA GeForce RTX 4070", 11.6);
        let v = values(&[("texture_detail", "full"), ("frame_generation", "2x"), ("frame_generator", "dlss"), ("full_reflections", "on")]);
        let l = LaunchOptions { card_budget: Some(15360), stream_budget: Some(8192), ..launch("series-x") };
        let t = plan(&m, &v, &l, Some((2560, 1440)), SIZES);
        let keys: Vec<_> = t.changes.iter().map(|c| (c.key, c.to.as_str())).collect();
        assert!(keys.contains(&("texture_detail", "1 level down")), "{keys:?}");
        assert!(keys.contains(&("full_reflections", "off")), "{keys:?}");
        assert!(keys.contains(&("cardBudget", "")), "{keys:?}");
        assert!(keys.contains(&("streamBudget", "")), "{keys:?}");
        assert!(!keys.iter().any(|(k, _)| matches!(*k, "console" | "frame_generation" | "frame_generator" | "resolution")), "2x DLSS on an RTX 40 stays: {keys:?}");
        assert_eq!(t.tier, "12 GB card");
    }

    #[test]
    fn a_16_gb_card_with_its_own_settings_needs_nothing() {
        let m = card("NVIDIA GeForce RTX 4070 Ti SUPER", 15.6);
        let v = values(&[("texture_detail", "full"), ("frame_generation", "2x"), ("frame_generator", "dlss")]);
        let t = plan(&m, &v, &launch("series-x"), Some((2560, 1440)), SIZES);
        let keys: Vec<_> = t.changes.iter().map(|c| (c.key, c.to.as_str())).collect();
        assert_eq!(keys, [("picture", "sharp")], "only the free texture upgrade");
        assert!(t.notes.is_empty());
        let mut sharp = v.clone();
        sharp.extend(crate::picture::changes("sharp").unwrap());
        assert!(plan(&m, &sharp, &launch("series-x"), Some((2560, 1440)), SIZES).changes.is_empty());
    }

    #[test]
    fn small_cards_get_series_s_and_lose_frame_generation() {
        let m = card("NVIDIA GeForce RTX 4060", 7.6);
        let v = values(&[("frame_generation", "2x")]);
        let t = plan(&m, &v, &launch("series-x"), None, SIZES);
        let keys: Vec<_> = t.changes.iter().map(|c| (c.key, c.to.as_str())).collect();
        assert!(keys.contains(&("console", "series-s")), "{keys:?}");
        assert!(keys.contains(&("frame_generation", "off")), "{keys:?}");
        assert!(!keys.iter().any(|(k, _)| *k == "texture_detail"), "Series S sizes textures for 8 GB: {keys:?}");
        let six = plan(&card("NVIDIA GeForce RTX 2060", 5.8), &Values::new(), &launch("series-s"), None, SIZES);
        assert!(six.changes.iter().any(|c| c.key == "texture_detail" && c.to == "2 levels down"));
    }

    #[test]
    fn dlss_frame_generation_moves_to_fsr_on_older_cards_and_to_2x_on_rtx_40() {
        let v = values(&[("frame_generation", "2x"), ("frame_generator", "dlss")]);
        let t = plan(&card("NVIDIA GeForce RTX 3080 Ti", 11.8), &v, &launch("series-x"), None, SIZES);
        assert!(t.changes.iter().any(|c| c.key == "frame_generator" && c.to == "fsr"), "{:?}", t.changes);
        let v = values(&[("frame_generation", "4x"), ("frame_generator", "dlss")]);
        let t = plan(&card("NVIDIA GeForce RTX 4080", 15.6), &v, &launch("series-x"), None, SIZES);
        assert!(t.changes.iter().any(|c| c.key == "frame_generation" && c.to == "2x"), "{:?}", t.changes);
    }

    #[test]
    fn a_resolution_bigger_than_the_screen_comes_down_and_little_ram_is_noted() {
        let mut m = card("NVIDIA GeForce RTX 4070", 11.6);
        m.ram_gb = 15.9;
        let l = LaunchOptions { resolution: "3840x2160".into(), ..launch("series-x") };
        let t = plan(&m, &values(&[("texture_detail", "1 level down")]), &l, Some((2560, 1440)), SIZES);
        assert!(t.changes.iter().any(|c| c.key == "resolution" && c.to == "2560x1440"), "{:?}", t.changes);
        assert!(t.notes.is_empty(), "16 GB is enough");
        m.ram_gb = 8.0;
        assert_eq!(plan(&m, &Values::new(), &l, None, SIZES).notes.len(), 1);
    }
}
