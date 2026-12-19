//! The screens the game can play on: name, how it's connected, what kind of screen it is
//! (monitor, TV, projector, laptop screen), its current and native resolution, refresh rate and
//! HDR. Tools shows them, and the PC check compares the game's output size with the screen it
//! plays on: the game's own 4K output on a 1440p monitor fills video memory with 4K buffers that
//! Windows then shrinks, for no sharper picture.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    /// The screen's own name (from its EDID), or a plain one when it gives none.
    pub name: String,
    /// "HDMI", "DisplayPort", "Built-in", "Wireless" and so on.
    pub connection: &'static str,
    /// "monitor", "tv", "projector" or "laptop".
    pub kind: &'static str,
    /// The desktop's size on it now (what borderless fullscreen fills).
    pub width: u32,
    pub height: u32,
    /// Its native size (its preferred mode), when Windows knows it.
    pub native_width: Option<u32>,
    pub native_height: Option<u32>,
    pub refresh_hz: Option<f64>,
    /// The main display, where the game opens.
    pub primary: bool,
    /// HDR: `Some(on)` where the screen supports it.
    pub hdr: Option<bool>,
}

/// Plain name of a `DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY` value.
pub fn connection_name(technology: i32) -> &'static str {
    match technology {
        0 => "VGA",
        1 | 2 | 3 => "Analog",
        4 => "DVI",
        5 => "HDMI",
        6 => "LVDS",
        9 => "SDI",
        10 | 18 => "DisplayPort",
        11 | 13 => "Built-in",
        12 => "UDI",
        15 => "Wireless",
        16 | 17 => "USB / indirect",
        i32::MIN => "Built-in",
        _ => "Other",
    }
}

/// What kind of screen: laptop screens by their connection, projectors and TVs by their name.
/// Anything else is a monitor.
pub fn kind_of(name: &str, connection: &str) -> &'static str {
    if connection == "Built-in" {
        return "laptop";
    }
    let n = name.to_ascii_lowercase();
    let words: Vec<&str> = n.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let starts = |prefixes: &[&str]| words.iter().skip(1).any(|w| prefixes.iter().any(|p| w.starts_with(p)));
    let projector = n.contains("projector")
        || ["epson", "optoma", "xgimi", "nebula", "dangbei", "vankyo", "jmgo", "formovie", "hisense pl"].iter().any(|b| n.contains(b))
        // BenQ and ViewSonic make monitors too: only their projector lines.
        || (words.first() == Some(&"benq") && starts(&["tk", "ht", "w1", "w2", "w4", "w5", "gv", "gs", "th", "mw", "mh", "mx", "ms", "x3", "x5"]))
        || (words.first() == Some(&"viewsonic") && starts(&["px", "pg", "pa", "ls", "m1", "m2", "x1", "x2", "x10"]));
    if projector {
        return "projector";
    }
    let tv = words.iter().any(|w| *w == "tv" || *w == "hdtv" || *w == "bravia" || *w == "vizio" || *w == "roku")
        || n.starts_with("lg tv")
        || ["hisense", "tcl", "philips tv", "panasonic", "sharp", "insignia", "toshiba"].iter().any(|b| n.starts_with(b))
        || (n.starts_with("samsung") && words.iter().any(|w| w.starts_with("qn") || w.starts_with("un") || w.starts_with("qe") || w == &"q80" || w == &"s90"));
    if tv { "tv" } else { "monitor" }
}

/// The screen the game plays on: the primary display (where it opens), else the first.
pub fn game_screen(displays: &[Display]) -> Option<&Display> {
    displays.iter().find(|d| d.primary).or(displays.first())
}

/// The game's output size: the Resolution setting, or with it left at the game's own, the
/// console profile's stock output (Series X 4K, Series S 1080p).
pub fn game_output(resolution: &str, console: &str) -> (u32, u32) {
    parse_size(resolution).unwrap_or(if console == "series-x" { (3840, 2160) } else { (1920, 1080) })
}

pub fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.trim().split_once('x')?;
    Some((w.trim().parse().ok().filter(|&w| w > 0)?, h.trim().parse().ok().filter(|&h| h > 0)?))
}

/// The Resolution choice that fits the screen best: its exact size if offered, else the largest
/// offered size that fits it with the closest shape. `None` when nothing fits.
pub fn best_choice(screen: (u32, u32), choices: &[(u32, u32)]) -> Option<(u32, u32)> {
    if choices.contains(&screen) {
        return Some(screen);
    }
    let aspect = |(w, h): (u32, u32)| f64::from(w) / f64::from(h);
    let want = aspect(screen);
    choices
        .iter()
        .copied()
        .filter(|&(w, h)| w <= screen.0 && h <= screen.1)
        .min_by(|&a, &b| {
            let by_shape = (aspect(a) - want).abs().total_cmp(&(aspect(b) - want).abs());
            by_shape.then((b.0 * b.1).cmp(&(a.0 * a.1)))
        })
}

/// How the game's output compares with the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Matches,
    /// Larger than the screen: wasted buffers and GPU time. Carries the choice to use.
    Larger((u32, u32)),
    /// Smaller than the screen: Windows stretches it (fine for speed, softer picture).
    Smaller((u32, u32)),
}

pub fn compare(output: (u32, u32), screen: (u32, u32), choices: &[(u32, u32)]) -> Fit {
    let best = best_choice(screen, choices).unwrap_or(screen);
    if output == screen || output == best {
        Fit::Matches
    } else if output.0 > screen.0 || output.1 > screen.1 {
        Fit::Larger(best)
    } else {
        Fit::Smaller(best)
    }
}

/// "LG ULTRAGEAR (DisplayPort, 2560×1440 at 165 Hz, HDR)"
pub fn describe(d: &Display) -> String {
    let mut parts = vec![d.connection.to_owned(), format!("{}×{}", d.width, d.height)];
    if let Some(hz) = d.refresh_hz {
        parts[1] = format!("{} at {} Hz", parts[1], hz.round());
    }
    if d.hdr == Some(true) {
        parts.push("HDR on".into());
    }
    format!("{} ({})", d.name, parts.join(", "))
}

#[cfg(windows)]
pub fn detect() -> Vec<Display> {
    use windows::Win32::Devices::Display::*;
    use windows::Win32::Foundation::ERROR_SUCCESS;

    let (mut paths_len, mut modes_len) = (0u32, 0u32);
    // SAFETY: Windows writes the two counts.
    if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths_len, &mut modes_len) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); paths_len as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modes_len as usize];
    // SAFETY: the arrays hold the counts Windows gave; it writes at most that many.
    let ok = unsafe {
        QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths_len, paths.as_mut_ptr(), &mut modes_len, modes.as_mut_ptr(), None)
    };
    if ok != ERROR_SUCCESS {
        return Vec::new();
    }
    paths.truncate(paths_len as usize);
    modes.truncate(modes_len as usize);

    let header = |kind: DISPLAYCONFIG_DEVICE_INFO_TYPE, size: usize, path: &DISPLAYCONFIG_PATH_INFO| DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: kind,
        size: size as u32,
        adapterId: path.targetInfo.adapterId,
        id: path.targetInfo.id,
    };
    let mut out = Vec::new();
    for path in &paths {
        // SAFETY: without QDC_VIRTUAL_MODE_AWARE the union holds the mode index.
        let source = unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize;
        let Some(mode) = modes.get(source).filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE) else { continue };
        // SAFETY: a source mode, by its type.
        let source_mode = unsafe { mode.Anonymous.sourceMode };

        let mut name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: header(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(), path),
            ..Default::default()
        };
        // SAFETY: the header names this packet's type and size.
        let named = unsafe { DisplayConfigGetDeviceInfo(&mut name.header) } == 0;
        let friendly = if named {
            String::from_utf16_lossy(&name.monitorFriendlyDeviceName).trim_end_matches('\0').trim().to_owned()
        } else {
            String::new()
        };
        let connection = connection_name(path.targetInfo.outputTechnology.0);

        let mut preferred = DISPLAYCONFIG_TARGET_PREFERRED_MODE {
            header: header(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE, size_of::<DISPLAYCONFIG_TARGET_PREFERRED_MODE>(), path),
            ..Default::default()
        };
        // SAFETY: as above.
        let native = (unsafe { DisplayConfigGetDeviceInfo(&mut preferred.header) } == 0 && preferred.width > 0)
            .then_some((preferred.width, preferred.height));

        let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
            header: header(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(), path),
            ..Default::default()
        };
        // SAFETY: as above; the union's value holds the bit fields.
        let hdr = (unsafe { DisplayConfigGetDeviceInfo(&mut color.header) } == 0)
            .then(|| unsafe { color.Anonymous.value })
            .filter(|bits| bits & 1 != 0)
            .map(|bits| bits & 2 != 0);

        let rate = path.targetInfo.refreshRate;
        let refresh_hz = (rate.Denominator != 0 && rate.Numerator != 0)
            .then(|| f64::from(rate.Numerator) / f64::from(rate.Denominator));
        let name = if friendly.is_empty() {
            if connection == "Built-in" { "Laptop screen".to_owned() } else { "Display".to_owned() }
        } else {
            friendly
        };
        out.push(Display {
            kind: kind_of(&name, connection),
            name,
            connection,
            width: source_mode.width,
            height: source_mode.height,
            native_width: native.map(|n| n.0),
            native_height: native.map(|n| n.1),
            refresh_hz,
            primary: source_mode.position.x == 0 && source_mode.position.y == 0,
            hdr,
        });
    }
    out
}

#[cfg(not(windows))]
pub fn detect() -> Vec<Display> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHOICES: &[(u32, u32)] = &[
        (3840, 2400), (3840, 2160), (3440, 1440), (2560, 1600), (2560, 1440), (1920, 1200), (1920, 1080),
        (1680, 1050), (1664, 936), (1280, 800), (1280, 720),
    ];

    fn screen(name: &str, connection: &'static str, w: u32, h: u32, primary: bool) -> Display {
        Display {
            name: name.into(), connection, kind: kind_of(name, connection), width: w, height: h,
            native_width: Some(w), native_height: Some(h), refresh_hz: Some(144.0), primary, hdr: None,
        }
    }

    #[test]
    fn screens_are_sorted_into_monitors_tvs_projectors_and_laptops() {
        assert_eq!(kind_of("LG ULTRAGEAR", "DisplayPort"), "monitor");
        assert_eq!(kind_of("DELL S2721DGF", "DisplayPort"), "monitor");
        assert_eq!(kind_of("LG TV SSCR2", "HDMI"), "tv");
        assert_eq!(kind_of("SONY TV  *00", "HDMI"), "tv");
        assert_eq!(kind_of("Hisense", "HDMI"), "tv");
        assert_eq!(kind_of("SAMSUNG QN90B", "HDMI"), "tv");
        assert_eq!(kind_of("SAMSUNG Odyssey G7", "DisplayPort"), "monitor");
        assert_eq!(kind_of("Odyssey OLED G8", "DisplayPort"), "monitor");
        assert_eq!(kind_of("EPSON PJ", "HDMI"), "projector");
        assert_eq!(kind_of("BenQ TK700", "HDMI"), "projector");
        assert_eq!(kind_of("BenQ EX2780Q", "DisplayPort"), "monitor");
        assert_eq!(kind_of("ViewSonic PX701-4K", "HDMI"), "projector");
        assert_eq!(kind_of("ViewSonic XG2431", "DisplayPort"), "monitor");
        assert_eq!(kind_of("Laptop screen", "Built-in"), "laptop");
        assert_eq!(connection_name(5), "HDMI");
        assert_eq!(connection_name(10), "DisplayPort");
        assert_eq!(connection_name(i32::MIN), "Built-in");
    }

    #[test]
    fn the_game_plays_on_the_primary_screen() {
        let screens = [screen("TV", "HDMI", 3840, 2160, false), screen("LG ULTRAGEAR", "DisplayPort", 2560, 1440, true)];
        assert_eq!(game_screen(&screens).unwrap().name, "LG ULTRAGEAR");
        assert_eq!(game_screen(&screens[..1]).unwrap().name, "TV");
        assert!(game_screen(&[]).is_none());
    }

    #[test]
    fn the_games_own_output_follows_the_console_profile() {
        assert_eq!(game_output("", "series-x"), (3840, 2160));
        assert_eq!(game_output("default", "series-s"), (1920, 1080));
        assert_eq!(game_output("2560x1440", "series-x"), (2560, 1440));
    }

    #[test]
    fn a_4k_output_on_a_1440p_monitor_asks_for_1440p() {
        assert_eq!(compare((3840, 2160), (2560, 1440), CHOICES), Fit::Larger((2560, 1440)));
        assert_eq!(compare((2560, 1440), (2560, 1440), CHOICES), Fit::Matches);
        assert_eq!(compare((3840, 2160), (3840, 2160), CHOICES), Fit::Matches);
        assert_eq!(compare((1920, 1080), (3840, 2160), CHOICES), Fit::Smaller((3840, 2160)));
        // A screen size the game doesn't offer: the largest that fits with the same shape.
        assert_eq!(compare((3840, 2160), (5120, 1440), CHOICES), Fit::Larger((3440, 1440)));
        assert_eq!(best_choice((1366, 768), CHOICES), Some((1280, 720)));
        assert_eq!(compare((1280, 720), (1366, 768), CHOICES), Fit::Matches);
        assert_eq!(best_choice((2560, 1080), CHOICES), Some((1920, 1080)));
        assert_eq!(best_choice((800, 600), CHOICES), None);
    }

    #[test]
    fn a_screen_reads_plainly() {
        let mut d = screen("LG ULTRAGEAR", "DisplayPort", 2560, 1440, true);
        d.hdr = Some(true);
        assert_eq!(describe(&d), "LG ULTRAGEAR (DisplayPort, 2560×1440 at 144 Hz, HDR on)");
    }
}
