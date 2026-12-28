//! Render every panel to its own PNG, with the same transparent corners the game leaves out.
//! Run `cargo run -p larp-overlay --example preview -- ember 1.25 output`.
//! A theme may also be a full launcher theme string. The same scale applies to every view.

use larp_overlay::perf::{Cpu, FrameGeneration, FrameWarp, Full, Lows, Pipelines};
use larp_overlay::settings::{Control::{self, *}, Info, PadLook, Row, Setting, Status, Tag, Tip};
use larp_overlay::{KeyHint, Limiter, Notice, PerfView, Picture, Pool, SettingsView, Theme, Vram};
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

const VERSION: &str = "0.8.3.103";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [theme, scale, folder] = args.as_slice() else {
        return Err("Usage: preview <theme> <scale> <output-folder>".into());
    };
    let theme = Theme::parse(&theme.to_string_lossy());
    let scale: f32 = scale.to_string_lossy().parse()?;
    if !scale.is_finite() || scale <= 0.0 {
        return Err("Scale must be finite and positive".into());
    }
    let folder = Path::new(folder);
    fs::create_dir_all(folder)?;
    let save = |name: &str, picture: Picture| png(&folder.join(format!("{name}.png")), &picture);

    let warning = Notice::Warning {
        headline: "VRAM nearly full, 7.1 of 7.2 GB".into(),
        detail: "FPS drops, stutters and blurry textures are likely. \
                 Lower the texture quality or upscaling mode.".into(),
        keys: vec![hint(&["F10"], "Settings"), hint(&["F11"], "Dismiss")],
    };
    save("warning", warning.draw(&theme, scale, 1280.0))?;
    save("warning-narrow", warning.draw(&theme, scale, 400.0))?;
    save("limiter", Notice::Limiter(limiter()).draw(&theme, scale, 1280.0))?;
    let progress = Notice::Progress {
        headline: "Preparing shaders".into(),
        detail: None,
        done: Some((5_607, 18_204)),
        warning: None,
    };
    save("progress", progress.draw(&theme, scale, 1280.0))?;
    let checking = Notice::Progress {
        headline: "Checking the shader cache".into(),
        detail: None,
        done: None,
        warning: None,
    };
    save("progress-checking", checking.draw(&theme, scale, 1280.0))?;
    let compiling = Notice::Progress {
        headline: "Loading shaders from the cache".into(),
        detail: Some("Compiling missing shaders".into()),
        done: Some((17_992, 18_204)),
        warning: Some("Low on virtual memory, up to 2 workers".into()),
    };
    save("progress-warning", compiling.draw(&theme, scale, 1280.0))?;

    let mut perf = PerfView {
        version: "0.7.8".into(),
        fps: Some(62.0),
        frames_ms: frames(480, &[
            (68, &[41.7]), (222, &[32.4, 35.1, 38.5, 39.2, 38.0, 35.2, 32.0]), (368, &[36.6]),
        ]),
        frame_ms: Some(16.1),
        render: Some(([1280, 720], [1920, 1080])),
        lows: Some(Lows { one_percent_ms: 38.8, tenth_percent_ms: 41.7, longest_ms: 41.7 }),
        ..Default::default()
    };
    let mut full = full();
    let cluster = PerfView {
        frames_ms: frames(480, &[
            (0, &[37.2]), (138, &[33.2, 35.1, 38.0, 41.7, 41.7, 39.5, 36.5, 36.5, 34.2, 32.0]),
            (165, &[38.3]), (322, &[40.0]), (479, &[35.6]),
        ]),
        full: Some(Box::new(full.clone())),
        ..perf.clone()
    };
    save("f9-cluster", cluster.draw(&theme, scale))?;
    for (count, one_percent_ms) in [(480, 30.0), (960, 18.2)] {
        let dense = PerfView {
            fps: Some(count as f32 / 8.0), frame_ms: Some(8000.0 / count as f32),
            frames_ms: frames(count, &[(count / 24, &[41.7]), (count / 2, &[34.5]), (count * 9 / 10, &[37.2])]),
            lows: Some(Lows { one_percent_ms, tenth_percent_ms: 41.7, longest_ms: 41.7 }),
            full: Some(Box::new(full.clone())),
            ..perf.clone()
        };
        save(&format!("f9-dense-{count}"), dense.draw(&theme, scale))?;
    }
    for (suffix, ratio) in [("", 1.0), ("-2x", 2.0), ("-4x", 4.0)] {
        perf.frame_generation = (ratio > 1.0).then(|| FrameGeneration {
            backend: "DLSS".into(), ratio, fps: 62.0 * ratio,
        });
        perf.full = None;
        perf.limiter = None;
        save(&format!("f9-compact{suffix}"), perf.draw(&theme, scale))?;
        perf.limiter = Some(Limiter { tip: Some("Lower the upscaling mode or draw distance".into()), ..limiter() });
        perf.full = Some(Box::new(full.clone()));
        save(&format!("f9-full{suffix}"), perf.draw(&theme, scale))?;
    }
    perf.full = None;
    let fast = PerfView {
        fps: Some(312.0), frame_ms: Some(3.2), frames_ms: vec![3.2; 2048], lows: None, render: None,
        frame_generation: Some(FrameGeneration { backend: String::new(), ratio: 4.0, fps: 1248.0 }),
        version: perf.version.clone(), ..Default::default()
    };
    save("f9-compact-four-digits", fast.draw(&theme, scale))?;
    perf.limiter = Some(Limiter {
        headline: "VRAM nearly full".into(), figure: Some("7.1 of 7.2 GB".into()),
        tip: Some("Lower the texture quality or upscaling mode".into()), urgent: true,
    });
    save("f9-compact-4x-vram", perf.draw(&theme, scale))?;
    perf.frame_generation = Some(FrameGeneration { backend: "DLSS".into(), ratio: 2.0, fps: 124.0 });
    full.vram = Some(vram());
    perf.limiter = Some(Limiter { tip: Some("Lower the upscaling mode".into()), ..limiter() });
    full.cpu = Some(Cpu { own: 46.0, pc: 93.0, busiest_thread: Some(71.0) });
    full.copied_mb = Some(18.4);
    full.shared = Some((mb(480), mb(16_384)));
    full.frame_warp = Some(FrameWarp::Active { input_age_ms: 4.7, gpu_ms: 0.8, degrees: 1.2 });
    full.pipelines = Pipelines { ready: 18_204, making: 4, queued: 37 };
    perf.full = Some(Box::new(full));
    save("f9-everything", perf.draw(&theme, scale))?;

    for page in pages() {
        let name = if page.side == 3 { INNER[page.inner] } else { SIDE[page.side] };
        let file = format!("f10-{}", name.to_lowercase().replace(' ', "-"));
        save(&file, view(page).draw(&theme, scale))?;
    }
    save("f10-graphics-blocked", blocked_frame_generation().draw(&theme, scale))?;
    Ok(())
}

/// DLSS frame generation picked in a session that did not load it, with the
/// longest advice F10 gives.
fn blocked_frame_generation() -> SettingsView {
    let mut view = view(pages().into_iter().find(|p| p.side == 1).unwrap());
    let selected = view.rows.iter()
        .position(|row| matches!(row, Row::Setting(s) if s.label == "Frame generation")).unwrap();
    view.rows.insert(selected + 1, st("Frame generation type", "DLSS", 1, 4));
    for (row, value) in [(selected, "4x"), (selected + 1, "DLSS")] {
        let Row::Setting(setting) = &mut view.rows[row] else { unreachable!() };
        setting.control = Stepper { value: value.into(), index: 1, count: 4 };
        setting.changed = true;
        setting.tag = Some(Tag { text: "Restart required".into(), warn: true });
    }
    view.selected = selected + 1;
    view.tip = None;
    view.info = Info {
        title: "Frame generation type".into(),
        notice: Some("DLSS was not loaded when the game started. On RTX 20 and 30, turn on Unlock frame generation \
                      or DLSS INT8 in the launcher, then restart the game. To use frame generation now, pick FSR.".into()),
        about: "DLSS works on RTX 40 and 50. On RTX 20 and 30 it needs Unlock frame generation or DLSS INT8 in the \
                launcher. FSR and XeSS give 2x on NVIDIA and AMD GPUs. XeSS applies after a restart.".into(),
        facts: [("Applies", "After a restart"), ("Generating now", "Off"), ("Ready now", "FSR"), ("Default", "Auto (FSR)")]
            .map(|(name, value)| (name.into(), value.into())).into(),
        reset: true,
    };
    view.waiting = 2;
    view.status = Some(Status { text: "Frame generation is not running.".into(), problem: true });
    view
}

fn hint(keys: &[&str], action: &str) -> KeyHint {
    KeyHint { keys: keys.iter().map(|key| key.to_string()).collect(), action: action.into() }
}

fn limiter() -> Limiter {
    Limiter {
        headline: "GPU is the limit".into(),
        figure: Some("97% busy".into()),
        tip: Some("Turn on frame generation or lower the upscaling mode".into()),
        urgent: false,
    }
}

fn mb(value: u64) -> u64 {
    value << 20
}

fn vram() -> Vram {
    let pools: Vec<_> = [
        ("Streamed", 2662), ("Textures", 1536), ("Geometry", 922),
        ("Ray tracing", 717), ("Copies", 410), ("Other", 307),
    ].into_iter().map(|(name, size)| Pool { name: name.into(), bytes: mb(size) }).collect();
    Vram { used: pools.iter().map(|p| p.bytes).sum(), target: Some(mb(7373)), budget: mb(8192), pools }
}

// Eight repeatable seconds of frame pacing, including the time spent in hitches.
fn frames(count: usize, spikes: &[(usize, &[f32])]) -> Vec<f32> {
    let mut frames: Vec<_> = (0..count).map(|i| {
        let t = i as f32;
        8000.0 / count as f32 + 0.8 * (t / 9.0).sin() + 1.1 * (t * 2.6).sin()
    }).collect();
    for &(start, values) in spikes {
        frames[start..start + values.len()].copy_from_slice(values);
    }
    let normal = frames.iter().filter(|&&ms| ms < 30.0).count();
    let correction = (8000.0 - frames.iter().sum::<f32>()) / normal as f32;
    for ms in &mut frames {
        if *ms < 30.0 {
            *ms += correction;
        }
    }
    frames
}

fn full() -> Full {
    let pools: Vec<_> = [
        ("Streamed", 2458), ("Textures", 1536), ("Ray tracing", 1126),
        ("Geometry", 717), ("Frame gen", 410), ("Other", 307),
    ].into_iter().map(|(name, size)| Pool { name: name.into(), bytes: mb(size) }).collect();
    Full {
        gpu_percent: Some(97.0),
        cpu: Some(Cpu { own: 46.0, pc: 52.0, busiest_thread: Some(71.0) }),
        ram: mb(11469),
        ram_total: mb(32768),
        vram: Some(Vram { used: pools.iter().map(|p| p.bytes).sum(), target: None, budget: mb(7373), pools }),
        pipelines: Pipelines { ready: 18_204, ..Default::default() },
        ..Default::default()
    }
}

fn h(t: &str) -> Row { Row::Heading { title: t.into(), note: None, major: false } }
fn s(l: &str, c: Control) -> Row { Row::Setting(Setting { label: l.into(), control: c, changed: false, tag: None, help: false }) }
fn st(l: &str, v: &str, i: usize, n: usize) -> Row { s(l, Stepper { value: v.into(), index: i, count: n }) }
fn sl(l: &str, v: &str, f: f32) -> Row { s(l, Slider { value: v.into(), fraction: f }) }
fn sw(l: &str, on: bool) -> Row { s(l, Switch(on)) }
fn b(l: &str, t: &str) -> Row { s(l, Button(t.into())) }
fn pad(l: &str, n: u8) -> Row { s(l, Pad { buttons: vec![n], look: PadLook::Xbox, listening: false }) }
fn ch(mut r: Row) -> Row { if let Row::Setting(s) = &mut r { s.changed = true } r }
fn re(mut r: Row, warn: bool) -> Row { if let Row::Setting(s) = &mut r { s.tag = Some(Tag { text: "After restart".into(), warn }) } r }
struct Page { side: usize, inner: usize, lead: &'static str, rows: Vec<Row>, sel: usize, about: &'static str,
    facts: Vec<(&'static str, &'static str)>, reset: bool, help: Vec<&'static str>, tip: Option<(&'static str, &'static str, Vec<(&'static str, &'static str)>)>, pad: bool, waiting: usize }
const SIDE: [&str; 5] = ["Game", "Graphics", "Display", "Controls", "Advanced"];
const INNER: [&str; 3] = ["Mouse and keyboard", "Controller", "DualSense"];

fn pages() -> Vec<Page> { vec![
 Page { side: 0, inner: 0, lead: "Back to the game, saves, restarting and leaving.", rows: vec![
   b("Back to the game", "Resume"),
   h("Saves"), b("Back up saves now", "Back up"), s("Last backup", Fixed("Today, 11:16 PM".into())),
   h("Restart"), b("Restart the game", "Restart"),
   h("Leave"), b("Quit to the launcher", "Quit"), b("Quit to the desktop", "Quit")],
   sel: 0, about: "Closes this menu. F10 or Esc does the same.", facts: vec![], reset: false, help: vec![], tip: None, pad: false, waiting: 0 },
 Page { side: 1, inner: 0, lead: "How the game looks and how much your graphics card does.", rows: vec![
   h("Picture"), st("Picture level", "Sharp", 1, 3), ch(st("Upscaling", "DLSS", 1, 4)), ch(st("Upscaling mode", "Quality", 3, 6)),
   ch(sl("Sharpness", "0.5", 0.5)), sw("Ray Reconstruction", false),
   h("Smoothness"), st("Frame generation", "Off", 0, 4), st("NVIDIA Reflex", "On", 1, 3), sw("Smooth frame pacing", false),
   h("Detail"), st("Texture quality", "Full", 2, 3), re(sw("16x anisotropic filtering", true), false), sl("Draw distance", "100%", 0.8)],
   sel: 3, about: "Lower modes draw fewer pixels for a higher frame rate. Native draws at full resolution.",
   facts: vec![("Applies", "Now"), ("Default", "Balanced")], reset: true,
   help: vec!["Picture level", "Upscaling", "Upscaling mode", "Ray Reconstruction", "Frame generation", "NVIDIA Reflex", "Smooth frame pacing", "16x anisotropic filtering"],
   tip: Some(("Ray Reconstruction", "Ray-traced reflections and shadows start out grainy. This uses AI to clean them up, so reflections look sharper and shimmer less.",
     vec![("Needs", "An RTX card and DLSS"), ("Costs", "More video memory")])), pad: false, waiting: 0 },
 Page { side: 3, inner: 0, lead: "Your keys are set in the launcher, on its Controls page.", rows: vec![
   h("Mouse"), ch(sl("Aim sensitivity", "0.0022", 0.55)), sl("Weapon wheel sensitivity", "0.135", 0.43), sw("Invert Y axis", false), sw("Scroll wheel switches weapons", true),
   h("Keyboard"), st("Sprint", "Hold", 3, 4), st("Button icons", "Auto", 0, 4),
   h("Driving"), st("Camera auto-center", "Auto", 1, 3), st("Gas ramp", "500 ms", 2, 6),
   h("Aircraft"), sw("Bumper yaw", false)],
   sel: 1, about: "How far the view turns as you move the mouse. The [ and ] keys also change it while you play.", facts: vec![("Applies", "Now"), ("Default", "0.0015")], reset: true,
   help: vec!["Button icons", "Camera auto-center", "Gas ramp", "Bumper yaw"],
   tip: Some(("Gas ramp", "A key is either up or down, so W would floor the gas at once. This eases it in over the time you pick, for fewer burnouts.", vec![("Off", "Full gas at once")])), pad: false, waiting: 0 },
 Page { side: 3, inner: 2, lead: "For PlayStation controllers.", rows: vec![
   h("Triggers and vibration"), sl("Vibration strength", "100%", 0.8), sl("Trigger strength", "100%", 0.8), sw("Aim trigger", true), sw("Shoot trigger", true), sw("Gas and brake triggers", true),
   h("Sound and light"), sw("Controller speaker", true), sl("Speaker volume", "80%", 0.8), sw("Phone calls on the speaker", true), sw("Light bar", true),
   h("Touchpad"), sl("Touchpad sensitivity", "100%", 0.5)],
   sel: 2, about: "How strongly the triggers push back when you aim, shoot and drive.", facts: vec![("Applies", "Now"), ("Default", "100%")], reset: false,
   help: vec!["Trigger strength", "Aim trigger", "Shoot trigger", "Light bar"], tip: None, pad: true, waiting: 0 },
 Page { side: 4, inner: 0, lead: "Console settings nobody tuned for PC. Change one at a time.", rows: vec![
   h("Rendering"), st("Temporal anti-aliasing", "1", 1, 3), st("Motion blur strength", "1", 3, 6),
   h("Shadows and ray tracing"), ch(st("Sun shadows", "3", 3, 4)), st("Local light shadows", "2", 2, 4), re(st("Ray-traced sun shadows", "1", 1, 3), false), re(st("Ray-tracing detail", "2", 2, 4), true),
   h("Lighting and fog"), st("Global illumination", "2", 2, 4), st("Fog and light shafts", "2", 2, 4),
   h("Water and reflections"), st("Water", "2", 2, 4), st("Reflections", "2", 2, 4)],
   sel: 9, about: "Quality of light that bounces off surfaces.", facts: vec![("Applies", "Now"), ("Default", "2")], reset: false,
   help: vec!["Temporal anti-aliasing", "Local light shadows", "Ray-traced sun shadows", "Ray-tracing detail", "Global illumination", "Fog and light shafts"],
   tip: Some(("Global illumination", "Sunlight bounces off roads and walls and brightens the shade around them. Higher makes shaded streets and rooms look more natural.", vec![])), pad: true, waiting: 1 },
]}

fn view(mut p: Page) -> SettingsView {
    let find = |name: &str| p.rows.iter().position(|r| matches!(r, Row::Setting(s) if s.label == name)).expect(name);
    let Row::Setting(on) = &p.rows[p.sel] else { panic!() };
    let info = Info { title: on.label.clone(), notice: None, about: p.about.into(), facts: p.facts.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect(), reset: p.reset };
    let press = matches!(on.control, Button(_) | Pad { .. });
    let k = |a: &'static str, b: &'static str| if p.pad { a } else { b };
    let mut hints = vec![if p.pad { hint(&["LB", "RB"], "Section") } else { hint(&["Tab"], "Section") }];
    if p.side == 3 { hints.push(if p.pad { hint(&["LT", "RT"], "Tab") } else { hint(&["Q", "E"], "Tab") }); }
    hints.push(if press { hint(&[k("A", "Enter")], "Choose") } else if p.pad { hint(&["D-pad"], "Change") } else { hint(&["Left", "Right"], "Change") });
    if !p.help.is_empty() { hints.push(hint(&[k("X", "H")], "What's this?")); }
    if p.reset { hints.push(hint(&[k("Y", "R")], "Reset")); }
    let tip = p.tip.as_ref().map(|(n, w, f)| Tip {
        row: find(n), text: (*w).into(), facts: f.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect(),
    });
    for row in &mut p.rows {
        if let Row::Setting(s) = row { s.help = p.help.contains(&s.label.as_str()) }
    }
    SettingsView {
        version: VERSION.into(), tabs: SIDE.map(String::from).into(), tab: p.side,
        inner: if p.side == 3 { INNER.map(String::from).into() } else { vec![] }, inner_tab: p.inner,
        lead: p.lead.into(), waiting: p.waiting, close: k("B", "Esc").into(),
        limiter: Some(limiter()), fps: Some(62.0), vram: Some(vram()),
        rows: p.rows, selected: p.sel, info, tip, hints, ..Default::default()
    }
}

// PNG with unfiltered RGBA rows and stored DEFLATE blocks, for this example only.
fn png(path: &Path, picture: &Picture) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(b"\x89PNG\r\n\x1a\n")?;
    let mut header = picture.width.to_be_bytes().to_vec();
    header.extend(picture.height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(&mut file, b"IHDR", &header)?;

    let mut data = vec![0x78, 0x01]; // zlib, no compression
    let mut row = Vec::with_capacity(1 + picture.width as usize * 4);
    let (mut a, mut b) = (1u32, 0u32);
    for (y, pixels) in picture.pixels.chunks_exact(picture.width as usize).enumerate() {
        row.clear();
        row.push(0);
        let span = picture.span(y as u32);
        for (x, rgb) in pixels.iter().enumerate() {
            row.extend_from_slice(rgb);
            row.push(if span.contains(&(x as u32)) { 255 } else { 0 });
        }
        for &byte in &row {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        let mut blocks = row.chunks(u16::MAX as usize);
        while let Some(block) = blocks.next() {
            let len = block.len() as u16;
            data.push(u8::from(y + 1 == picture.height as usize && blocks.len() == 0));
            data.extend(len.to_le_bytes());
            data.extend((!len).to_le_bytes());
            data.extend_from_slice(block);
        }
    }
    data.extend(((b << 16) | a).to_be_bytes()); // Adler-32
    chunk(&mut file, b"IDAT", &data)?;
    chunk(&mut file, b"IEND", &[])
}

fn chunk(file: &mut File, kind: &[u8; 4], bytes: &[u8]) -> io::Result<()> {
    let table = std::array::from_fn::<_, 256, _>(|i| {
        let mut c = i as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ if c & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
        c
    });
    let mut crc = !0u32;
    for &byte in kind.iter().chain(bytes) {
        crc = table[usize::from(crc as u8 ^ byte)] ^ (crc >> 8);
    }
    file.write_all(&(bytes.len() as u32).to_be_bytes())?;
    file.write_all(kind)?;
    file.write_all(bytes)?;
    file.write_all(&(!crc).to_be_bytes())
}
