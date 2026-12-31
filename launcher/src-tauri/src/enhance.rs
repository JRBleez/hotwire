//! Hotwire: the Enhancements page. Which of the graphics and controller files (`runtimes.rs`) this
//! PC should have, which are extras, which ones the settings use now, and what goes without them.

use serde::Serialize;

use crate::{
    config::LaunchOptions,
    runtimes::{self, Status},
    settings::Values,
    tuning::Machine,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The engine asks for it.
    Needed,
    Recommended,
    Optional,
    /// Does nothing on this PC.
    Unsuited,
}

/// What a file set is for on this PC.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    pub name: &'static str,
    /// What it does for the game.
    pub about: &'static str,
    pub level: Level,
    /// Why it has that level here.
    pub why: String,
    /// The setting that uses it now.
    pub used_by: Option<String>,
    /// What is lost without it.
    pub without: &'static str,
    /// Where it's switched on, or the launch option with a switch on the page.
    pub turn_on: &'static str,
    pub switch: Option<&'static str>,
    /// Download size in bytes.
    pub download: u64,
}

#[derive(Serialize)]
pub struct Item {
    #[serde(flatten)]
    pub status: Status,
    #[serde(flatten)]
    pub advice: Advice,
}

#[derive(Serialize)]
pub struct Enhancements {
    /// Empty when the card couldn't be read.
    pub gpu: String,
    pub items: Vec<Item>,
}

/// What `id` is for on `m`, with the game settings and launch options as they are.
pub fn advise(id: &str, m: &Machine, values: &Values, launch: &LaunchOptions) -> Option<Advice> {
    use Level::{Needed, Optional, Recommended, Unsuited};
    let value = |key: &str| values.get(key).map_or("default", String::as_str);
    let rtx = m.nvidia && m.gpu.to_ascii_uppercase().contains("RTX");
    let read = !m.gpu.is_empty();
    let upscaler = value("upscaler");
    let frames = value("frame_generation");
    let generated = !matches!(frames, "off" | "default");
    let generator = match value("frame_generator") {
        "default" if rtx => "dlss",
        "default" => "fsr",
        other => other,
    };
    let dlss_frames = rtx && generated && generator == "dlss";
    let said = |used: bool, by: &str| used.then(|| by.to_owned());
    // Only for GeForce RTX: `level` and why there, and on anything else.
    let rtx_only = |level: Level, why: &str| {
        if !read {
            (Optional, "Hotwire couldn't read your graphics card. This one is only for GeForce RTX.".to_owned())
        } else if rtx {
            (level, why.to_owned())
        } else {
            (Unsuited, "Only works on GeForce RTX cards.".to_owned())
        }
    };
    // RTX 20 and 30, which NVIDIA leaves out of frame generation.
    let older = matches!(m.rtx, Some(20 | 30));
    let advice = match id {
        "agility" => Advice {
            name: "Direct3D 12 runtime",
            about: "Microsoft's newest graphics runtime. The engine draws the game with it.",
            level: Needed,
            why: "Hotwire's engine asks for it on every PC.".into(),
            used_by: Some("the engine".into()),
            without: "The game may not start, or may crash.",
            turn_on: "",
            switch: None,
            download: 35_006_223,
        },
        "sdl" => Advice {
            name: "Controller support",
            about: "Lets the game see PlayStation controllers, by cable or Bluetooth. Xbox controllers work either way.",
            level: Recommended,
            why: "Small, and it saves trouble when you plug in a controller.".into(),
            used_by: Some("controllers".into()),
            without: "PlayStation controllers stop working in the game. Xbox controllers, keyboard and mouse still work.",
            turn_on: "",
            switch: None,
            download: 1_166_032,
        },
        "dlss" => {
            let (level, why) = rtx_only(Recommended, "The best mix of frame rate and sharpness on your card.");
            Advice {
                name: "DLSS upscaling",
                about: "A higher frame rate with a sharp picture: the game draws fewer pixels and NVIDIA's AI fills in the rest.",
                level,
                why,
                used_by: said(upscaler == "dlss", "Upscaler: DLSS"),
                without: "DLSS can't run, so expect a lower frame rate or a softer picture.",
                turn_on: "Game settings, Upscaler",
                switch: None,
                download: 58_956_912,
            }
        }
        "dlss-rr" => {
            let (level, why) = rtx_only(Recommended, "Works with DLSS upscaling on your card.");
            Advice {
                name: "DLSS Ray Reconstruction",
                about: "Cleaner, steadier ray-traced reflections and shadows.",
                level,
                why,
                used_by: said(value("ray_reconstruction") == "on", "Ray Reconstruction: On")
                    .or_else(|| said(value("raw_reflections") == "on", "Raw reflections: On")),
                without: "Ray-traced reflections and shadows look noisier.",
                turn_on: "Game settings, Ray Reconstruction",
                switch: None,
                download: 48_343_664,
            }
        }
        "streamline" => {
            // Frame generation takes about a gigabyte of video memory (`tuning.rs`).
            let roomy = m.vram_gb >= 10.0;
            let (level, why) = match m.rtx {
                Some(s) if s >= 40 && roomy => rtx_only(Recommended, "Built for RTX 40 and 50 cards like yours."),
                Some(s) if s >= 40 => rtx_only(Optional, "Your card can do it, but it takes about 1 GB of video memory you don't have spare."),
                _ if older => rtx_only(Optional, "On RTX 20 and 30 cards it also needs the frame generation unlocker below."),
                _ => rtx_only(Optional, "Needs an RTX 40 or 50 card to run on its own."),
            };
            Advice {
                name: "DLSS Frame Generation",
                about: "Smoother motion: NVIDIA's AI adds frames between the ones the game draws.",
                level,
                why,
                used_by: said(dlss_frames, &format!("Frame generation: {frames} with DLSS")),
                without: "DLSS frame generation can't run, so motion is less smooth.",
                turn_on: "Game settings, Frame generation",
                switch: None,
                download: 276_016_170,
            }
        }
        "mfg" => {
            let (level, why) = match m.rtx {
                Some(s) if s >= 50 => rtx_only(Unsuited, "Your RTX 50 card does all of this without it."),
                Some(40) => rtx_only(Optional, "Only for 3x and 4x. Your RTX 40 card does 2x without it."),
                _ => rtx_only(Optional, "Lets RTX 20 and 30 cards use DLSS Frame Generation."),
            };
            // The accelerator brings its own way for RTX 20 and 30 cards.
            let applies = older && launch.dlss_int8 == "off" || m.rtx == Some(40) && matches!(frames, "3x" | "4x");
            Advice {
                name: "Frame generation unlocker",
                about: "Opens up more DLSS frame generation than NVIDIA allows on your card. Made by the community, not by NVIDIA, and it can cause crashes.",
                level,
                why,
                used_by: said(launch.use_mfg_unlocker && dlss_frames && applies, &format!("Frame generation: {frames} with DLSS")),
                without: "Your card can't make the generated frames your settings ask for.",
                turn_on: "",
                switch: Some("useMfgUnlocker"),
                download: 5_365_303,
            }
        }
        "dlss-int8" => {
            let (level, why) = match m.rtx {
                Some(s) if s >= 40 => rtx_only(Unsuited, "Only helps RTX 20 and 30 cards."),
                _ => rtx_only(Optional, "Made for RTX 20 and 30 cards, where DLSS is heavier to run."),
            };
            Advice {
                name: "DLSS accelerator",
                about: "Makes DLSS lighter on RTX 20 and 30 cards. Made by the community, not by NVIDIA.",
                level,
                why,
                used_by: said(rtx && launch.dlss_int8 != "off", "its switch here"),
                without: "DLSS goes back to its normal speed.",
                turn_on: "",
                switch: Some("dlssInt8"),
                download: 145_644_848,
            }
        }
        "dlss-latewarp" => {
            let (level, why) = rtx_only(Optional, "An experiment. Try it if aiming feels slow.");
            Advice {
                name: "Reflex 2 Frame Warp",
                about: "Your aim shows on screen sooner. Experimental, and can smear edges.",
                level,
                why,
                used_by: said(value("frame_warp") == "on", "Reflex 2 Frame Warp: On"),
                without: "Frame Warp can't run, so aiming is a touch less direct.",
                turn_on: "Game settings, Reflex 2 Frame Warp",
                switch: None,
                download: 931_952,
            }
        }
        "fsr" => Advice {
            name: "AMD FSR",
            about: "Upscaling and 2x frame generation that work on any card.",
            level: if read && !rtx { Recommended } else { Optional },
            why: if !read {
                "Works on every card, so it's a safe pick.".into()
            } else if rtx {
                "Your card has DLSS, which looks better. FSR is a second choice.".into()
            } else {
                "The best upscaling and frame generation Hotwire has for your card.".into()
            },
            used_by: said(upscaler == "fsr", "Upscaler: FSR").or_else(|| said(generated && generator == "fsr", &format!("Frame generation: {frames} with FSR"))),
            without: "FSR can't run, so expect a lower frame rate or less smooth motion.",
            turn_on: "Game settings, Upscaler",
            switch: None,
            download: 87_382_832,
        },
        "xess" => Advice {
            name: "Intel XeSS",
            about: "Intel's upscaling and frame generation. Works on any card and does the most on Intel Arc.",
            level: if m.intel { Recommended } else { Optional },
            why: if m.intel { "Made for Intel cards like yours.".into() } else { "Another choice of upscaler, if you want to compare.".into() },
            used_by: said(upscaler == "xess", "Upscaler: XeSS").or_else(|| said(generated && generator == "xess", &format!("Frame generation: {frames} with XeSS"))),
            without: "XeSS can't run, so expect a lower frame rate or less smooth motion.",
            turn_on: "Game settings, Upscaler",
            switch: None,
            download: 76_839_749,
        },
        _ => return None,
    };
    Some(advice)
}

pub fn list(root: Option<&std::path::Path>, m: &Machine, values: &Values, launch: &LaunchOptions) -> Enhancements {
    let mut items: Vec<Item> = runtimes::list(root)
        .into_iter()
        .filter_map(|status| {
            let advice = advise(status.id(), m, values, launch)?;
            Some(Item { status, advice })
        })
        .collect();
    items.sort_by_key(|item| item.advice.level);
    Enhancements { gpu: m.gpu.clone(), items }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, rtx: Option<u32>, vram_gb: f64) -> Machine {
        let nvidia = name.contains("NVIDIA");
        Machine { gpu: name.into(), vram_gb, ram_gb: 32.0, cpu: String::new(), threads: 16, nvidia, intel: name.contains("Intel"), rtx }
    }

    fn values(pairs: &[(&str, &str)]) -> Values {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    fn at(m: &Machine, level: Level) -> Vec<&'static str> {
        runtimes::ids().filter(|id| advise(id, m, &Values::new(), &LaunchOptions::default()).unwrap().level == level).collect()
    }

    fn used(m: &Machine, v: &Values, l: &LaunchOptions) -> Vec<&'static str> {
        runtimes::ids().filter(|id| advise(id, m, v, l).unwrap().used_by.is_some()).collect()
    }

    #[test]
    fn every_card_gets_its_own_recommendations() {
        use Level::*;
        let m = card("NVIDIA GeForce RTX 4070", Some(40), 12.0);
        assert_eq!(at(&m, Needed), ["agility"]);
        assert_eq!(at(&m, Recommended), ["sdl", "dlss", "dlss-rr", "streamline"]);
        assert_eq!(at(&m, Unsuited), ["dlss-int8"]);
        let m = card("NVIDIA GeForce RTX 5080", Some(50), 16.0);
        assert_eq!(at(&m, Unsuited), ["dlss-int8", "mfg"]);
        let m = card("NVIDIA GeForce RTX 3060", Some(30), 12.0);
        assert_eq!(at(&m, Recommended), ["sdl", "dlss", "dlss-rr"]);
        assert_eq!(at(&m, Unsuited), [""; 0]);
        assert!(at(&card("NVIDIA GeForce RTX 4060", Some(40), 8.0), Optional).contains(&"streamline"), "8 GB has no room for it");
        for m in [card("AMD Radeon RX 7800 XT", None, 16.0), card("NVIDIA GeForce GTX 1080", None, 8.0)] {
            assert_eq!(at(&m, Recommended), ["sdl", "fsr"], "{}", m.gpu);
            assert_eq!(at(&m, Unsuited), ["dlss", "dlss-rr", "dlss-latewarp", "dlss-int8", "streamline", "mfg"], "{}", m.gpu);
        }
        assert_eq!(at(&card("Intel(R) Arc(TM) B580", None, 12.0), Recommended), ["sdl", "fsr", "xess"]);
        // A card that couldn't be read rules nothing out.
        assert_eq!(at(&card("", None, 0.0), Unsuited), [""; 0]);
    }

    #[test]
    fn says_what_the_settings_use() {
        let l = LaunchOptions::default();
        let m = card("NVIDIA GeForce RTX 4070 Ti SUPER", Some(40), 16.0);
        assert_eq!(used(&m, &Values::new(), &l), ["agility", "sdl"], "the game's own picture uses no upscaler files");
        let v = values(&[("upscaler", "dlss"), ("ray_reconstruction", "on"), ("frame_generation", "2x")]);
        assert_eq!(used(&m, &v, &l), ["agility", "sdl", "dlss", "dlss-rr", "streamline"]);
        // The unlocker counts only where the card needs it, and while it's switched on.
        let v = values(&[("upscaler", "dlss"), ("frame_generation", "3x"), ("frame_generator", "dlss")]);
        assert!(used(&m, &v, &l).contains(&"mfg"));
        assert!(!used(&m, &v, &LaunchOptions { use_mfg_unlocker: false, ..l.clone() }).contains(&"mfg"));
        let amd = card("AMD Radeon RX 7800 XT", None, 16.0);
        assert_eq!(used(&amd, &values(&[("frame_generation", "2x")]), &l), ["agility", "sdl", "fsr"]);
        assert_eq!(used(&amd, &values(&[("upscaler", "xess")]), &l), ["agility", "sdl", "xess"]);
    }
}
