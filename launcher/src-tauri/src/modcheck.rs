//! Hotwire: looks at a mod file the player dropped or picked, before anything is installed, and says
//! whether it fits Hotwire's engine.
//!
//! Three things are looked at. The signed list ([`List`]): a file with a fingerprint from the list is
//! that mod, and players' reports on it count. How it's laid out (`modstore::guess`): archives of the
//! game, other engines' loaders and things without a mod in them can't go in. And each plugin itself
//! ([`Plugin`]): what it was built for and what it loads. Nothing is ever run.
//!
//! Hotwire's engine loads plain `.dll` / `.asi` files and runs VISE and ViceHook. It has none of the
//! mod interfaces other engines call ([`OTHER_ENTRY`]), so a plugin that waits for one never starts.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::{
    fastermp,
    modstore::{self, Card, Entry, List, Named, Source, State, Store, Version},
    mods,
};

/// Keys Hotwire's own panels use.
const OUR_KEYS: &[&str] = &["F9", "F10"];
/// What other engines call to start a mod: LarpCity's, Victory's and the SDK on top of it.
const OTHER_ENTRY: &[&str] = &["larp_mod_main", "victory_", "modsdk_mod_"];
/// Libraries of other games' script hooks.
const OTHER_GAMES: &[(&str, &str)] = &[
    ("scripthookv.dll", "GTA V"),
    ("scripthookvdotnet.asi", "GTA V"),
    ("scripthookvdotnet3.dll", "GTA V"),
    ("ragepluginhook.exe", "GTA V"),
    ("menyoo.asi", "GTA V"),
    ("gta5.exe", "GTA V"),
    ("scripthookrdr2.dll", "Red Dead Redemption 2"),
    ("rdr2.exe", "Red Dead Redemption 2"),
    ("scripthook.dll", "GTA IV"),
    ("gtaiv.exe", "GTA IV"),
    ("gta_sa.exe", "GTA San Andreas"),
];
/// Windows files that some mods stand in for, beside the engine.
const STAND_INS: &[&str] = &["dxgi.dll", "d3d11.dll", "d3d12.dll", "d3d9.dll", "avrt.dll", "dbghelp.dll", "xinput1_3.dll", "xinput9_1_0.dll", "wininet.dll", "winhttp.dll"];

/* ------------------------------------------------------------------ plugin */

/// What a Windows plugin says about itself.
#[derive(Debug, Default, PartialEq)]
pub struct Plugin {
    pub x64: bool,
    pub dotnet: bool,
    /// Lower-case file names, with the functions taken from each.
    pub loads: BTreeMap<String, Vec<String>>,
    pub gives: BTreeSet<String>,
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn text_at(b: &[u8], at: usize) -> Option<String> {
    let rest = b.get(at..)?;
    let end = rest.iter().take(512).position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

impl Plugin {
    /// `None` when it isn't a Windows plugin at all.
    pub fn read(b: &[u8]) -> Option<Self> {
        if !b.starts_with(b"MZ") {
            return None;
        }
        let pe = u32_at(b, 0x3c)?;
        if b.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let x64 = u16_at(b, pe + 4)? == 0x8664;
        let (sections, optional) = (u16_at(b, pe + 6)?, pe + 24);
        let table = optional + u16_at(b, pe + 20)?;
        let folders = optional + if u16_at(b, optional)? == 0x20b { 112 } else { 96 };
        let folder = |n: usize| u32_at(b, folders + n * 8).filter(|at| *at != 0);
        let at = |rva: usize| {
            (0..sections.min(96)).find_map(|n| {
                let s = table + n * 40;
                let (size, start, raw_size, raw) = (u32_at(b, s + 8)?, u32_at(b, s + 12)?, u32_at(b, s + 16)?, u32_at(b, s + 20)?);
                (rva >= start && rva - start < size.max(raw_size)).then(|| rva - start + raw)
            })
        };
        let mut out = Self { x64, dotnet: folder(14).is_some(), ..Self::default() };
        if let Some(mut row) = folder(1).and_then(at) {
            for _ in 0..1024 {
                let Some(name) = u32_at(b, row + 12).filter(|n| *n != 0).and_then(at).and_then(|n| text_at(b, n)) else { break };
                let functions = out.loads.entry(name.to_ascii_lowercase()).or_default();
                let list = u32_at(b, row).filter(|n| *n != 0).or_else(|| u32_at(b, row + 16)).and_then(at);
                // By name only; 32-bit tables are laid out differently and never get this far.
                for n in 0..if x64 { 20_000 } else { 0 } {
                    let Some(entry) = list.and_then(|l| Some((u32_at(b, l + n * 8)?, u32_at(b, l + n * 8 + 4)?))) else { break };
                    if entry == (0, 0) {
                        break;
                    }
                    if entry.1 & 0x8000_0000 == 0
                        && let Some(f) = at(entry.0).and_then(|n| text_at(b, n + 2))
                    {
                        functions.push(f);
                    }
                }
                row += 20;
            }
        }
        if let Some(table) = folder(0).and_then(at)
            && let (Some(count), Some(names)) = (u32_at(b, table + 24), u32_at(b, table + 32).and_then(at))
        {
            out.gives = (0..count.min(20_000)).filter_map(|n| text_at(b, at(u32_at(b, names + n * 4)?)?)).collect();
        }
        Some(out)
    }

    fn other_engine(&self) -> bool {
        // One with a `DllMain` of its own to show for starts itself too.
        !self.gives.contains("DllMain") && self.gives.iter().any(|g| OTHER_ENTRY.iter().any(|e| g.starts_with(e)))
    }
}

/* ------------------------------------------------------------------- check */

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// Made for what Hotwire's engine runs, and nothing found against it.
    Fits,
    Unsure,
    /// It can't work, so it isn't installed.
    No,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reason {
    /// `good`, `note`, `warn` or `bad`.
    pub tone: &'static str,
    pub text: String,
}

/// What the page shows for one file before it's added.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    pub path: PathBuf,
    pub file: String,
    pub name: String,
    pub version: String,
    pub about: String,
    pub verdict: Verdict,
    pub why: Vec<Reason>,
    /// Helpers it runs on that aren't there yet.
    pub needs: Vec<Named>,
    /// It's installed already; adding it replaces that one.
    pub replaces: bool,
    /// A Kerosene release: installed as Kerosene.
    pub kerosene: bool,
}

impl Checked {
    fn say(&mut self, tone: &'static str, text: impl Into<String>) {
        let text = text.into();
        if self.why.iter().all(|w| w.text != text) {
            self.why.push(Reason { tone, text });
        }
        self.verdict = self.verdict.max(match tone {
            "bad" => Verdict::No,
            "warn" => Verdict::Unsure,
            _ => Verdict::Fits,
        });
    }
}

/// The signed list, with what the page knows about each mod in it.
pub struct Known<'a> {
    pub list: &'a List,
    pub cards: &'a [Card],
}

impl<'a> Known<'a> {
    fn card(&self, id: &str) -> Option<&'a Card> {
        self.cards.iter().find(|c| c.id == id)
    }
}

/// Whether Windows brings this library.
fn windows_has(name: &str) -> bool {
    if name.starts_with("api-ms-") || name.starts_with("ext-ms-") || !cfg!(windows) {
        return true;
    }
    std::env::var_os("SystemRoot").is_none_or(|root| Path::new(&root).join("System32").join(name).is_file())
}

fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase()
}

fn testers(c: &Card) -> Option<(&'static str, String)> {
    let Some(r) = c.report.filter(|r| r.near.of > 0) else {
        return match c.status.as_str() {
            "works" => Some(("good", "It was seen working on an engine like Hotwire's.".to_owned())),
            "broken" => Some(("warn", "It's reported broken on engines like Hotwire's.".to_owned())),
            _ => None,
        };
    };
    let text = format!("On engines like Hotwire's, {} of {} {} it works.", r.near.works, r.near.of, if r.near.of == 1 { "tester says" } else { "testers say" });
    Some((if r.near.works * 4 >= r.near.of * 3 { "good" } else if r.near.works * 4 <= r.near.of { "warn" } else { "note" }, text))
}

impl Store<'_> {
    /// Looks at one file. Never fails: what's wrong is the answer.
    pub fn check(&self, path: &Path, known: Option<&Known>) -> Checked {
        let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut c = Checked {
            path: path.to_owned(),
            name: path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            file,
            version: String::new(),
            about: String::new(),
            verdict: Verdict::Fits,
            why: Vec::new(),
            needs: Vec::new(),
            replaces: false,
            kerosene: false,
        };
        if let Err(error) = self.look(path, known, &mut c) {
            c.say("bad", format!("{error:#}."));
        }
        if c.verdict == Verdict::No {
            c.why.retain(|w| w.tone == "bad");
            c.needs.clear();
        }
        c
    }

    fn look(&self, path: &Path, known: Option<&Known>, c: &mut Checked) -> Result<()> {
        if path.is_dir() {
            c.say("bad", "That's a folder. Zip it (right-click, Compress to ZIP file) and drop the zip.");
            return Ok(());
        }
        match modstore::extension(path).as_str() {
            "zip" | "asi" | "dll" | "luau" => {}
            e @ ("7z" | "rar") => {
                c.say("bad", format!("Hotwire can't open .{e} files. Unpack it, zip the folder and drop the zip."));
                return Ok(());
            }
            "rpf" => {
                c.say("bad", "It replaces the game's own archives (.rpf). Hotwire doesn't install those.");
                return Ok(());
            }
            "oiv" | "cs" | "vb" => {
                c.say("bad", "That's a mod for GTA V.");
                return Ok(());
            }
            _ => {
                c.say("bad", "That isn't a mod file. Hotwire takes .zip, .asi, .dll and .luau.");
                return Ok(());
            }
        }
        let state = modstore::read_state(&self.layout.root)?;
        if let Some(version) = mods::kerosene_zip(path) {
            let (name, have) = ("Kerosene".to_owned(), mods::status(self.layout).kerosene.is_some());
            (c.name, c.version, c.kerosene, c.replaces) = (name, version, true, have);
            c.about = "Story-mode mod menu: spawner, outfits, teleports, freecam and more.".to_owned();
            c.say("good", "Made for engines like Hotwire's, and it brings the script hook it needs.");
            return Ok(());
        }
        let exact = known.and_then(|k| k.list.by_file(&modstore::hash_file(path).ok()?)).filter(|(e, _)| e.id != "kerosene");
        let mut source = modstore::open(path)?;
        let (plugins, wanted, mut name) = match exact {
            Some((entry, version)) if entry.by_hand().is_none() => {
                (everything(source.as_mut()), entry.requires.iter().map(|n| n.id.clone()).collect::<Vec<_>>(), (modstore::shown_name(entry), version.version.clone()))
            }
            _ => {
                let g = modstore::guess(source.as_mut(), &c.file)?;
                if !g.programs.is_empty() {
                    let names: Vec<String> = g.programs.iter().take(3).map(|p| p.rsplit('/').next().unwrap_or(p).to_owned()).collect();
                    let more = g.programs.len() - names.len();
                    c.say("note", format!("Hotwire leaves out the programs in it: {}{}.", names.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }));
                }
                let fastermp = fastermp::FILES.iter().all(|n| g.files.iter().any(|(_, to)| to.eq_ignore_ascii_case(&format!("{{mods}}/{n}"))));
                if fastermp {
                    (c.name, c.about, c.replaces) = (fastermp::NAME.to_owned(), fastermp::ABOUT.to_owned(), state.mods.contains_key(fastermp::ID));
                    c.say("good", "Hotwire's engine runs FasterMP.");
                    return Ok(());
                }
                let places = g.files.iter().filter(|(_, to)| matches!(modstore::extension(Path::new(to)).as_str(), "asi" | "dll")).cloned().collect();
                (places, g.needs, (g.name.unwrap_or_else(|| c.name.clone()), g.version.unwrap_or_default()))
            }
        };
        // Not by its fingerprint: a plugin with a name only one mod in the list has is most likely that one.
        let like = known.filter(|_| exact.is_none()).and_then(|k| plugins.iter().find_map(|(_, to)| k.list.by_plugin(&file_name(to))));
        // The list's word counts where it knows this file on engines like Hotwire's.
        let sure = exact.is_some_and(|(_, v)| v.builds.is_empty() || v.builds.contains_key(modstore::BUILD));
        self.plugins(source.as_mut(), &plugins, &wanted, sure, c)?;
        if c.verdict == Verdict::No {
            return Ok(());
        }
        if wanted.iter().any(|n| n == "vise") {
            c.say("good", "Made for VISE, which runs on Hotwire's engine.");
        } else if wanted.iter().any(|n| n == "vicehook") {
            c.say("good", "Made for ViceHook, which runs on Hotwire's engine.");
        }
        if let (Some(k), Some(entry)) = (known, exact.map(|(e, _)| e).or(like)) {
            self.listed(k, entry, exact.map(|(_, v)| v), &state, c);
            if like.is_some() && plugins.len() == 1 && name.0 == c.name {
                name.0 = modstore::shown_name(entry);
            }
        } else if wanted.is_empty() {
            c.say("warn", "Hotwire's engine can load it, but nothing in it says which engine it was made for.");
        }
        (c.name, c.version) = name;
        let id = exact.filter(|(e, _)| e.by_hand().is_none()).map_or_else(|| modstore::own_id(&c.name), |(e, _)| e.id.clone());
        c.replaces = state.mods.contains_key(&id);
        c.needs = wanted
            .into_iter()
            .filter(|n| !self.there(&state, n))
            .map(|n| Named { name: known.and_then(|k| k.list.get(&n)).map_or_else(|| label(&n), |e| e.name.clone()), id: n })
            .collect();
        Ok(())
    }

    /// A helper that's installed. One that's off comes on with the mod.
    fn there(&self, state: &State, id: &str) -> bool {
        match id {
            "vicehook" => state.hosted || state.mods.contains_key(id) || mods::status(self.layout).vice_hook,
            "kerosene" => mods::status(self.layout).kerosene.is_some(),
            _ => state.mods.contains_key(id),
        }
    }

    /// What the list and its players say about it.
    fn listed(&self, k: &Known, entry: &Entry, version: Option<&Version>, state: &State, c: &mut Checked) {
        let card = k.card(&entry.id);
        c.about = card.map(|c| c.summary.clone()).unwrap_or_default();
        let builds = version.or_else(|| entry.newest()).map(|v| &v.builds);
        if version.is_none() {
            c.say("note", format!("It looks like {} from the mod list. Installed from Browse, Hotwire can keep it up to date.", modstore::shown_name(entry)));
        }
        match card.and_then(testers) {
            Some((tone, text)) => c.say(tone, text),
            None if builds.is_some_and(|b| b.contains_key(modstore::BUILD)) => c.say("good", "The mod list has it down for engines like Hotwire's. Nobody has reported on it there yet."),
            None if builds.is_some_and(|b| !b.is_empty()) => c.say("warn", "The mod list only has it down for other engines."),
            None if c.why.iter().all(|w| w.tone != "good") => c.say("warn", "Hotwire's engine can load it, but nobody has said which engines it works on."),
            None => {}
        }
        if let Some(why) = entry.by_hand() {
            c.say("warn", format!("{why}, so adding just its files may not be enough."));
        }
        if let Some(card) = card {
            if card.controls {
                c.say("note", "It brings its own controls, which can clash with yours. Your key settings in Hotwire aren't changed.");
            }
            let clash: Vec<String> = card.hotkeys.iter().map(|k| k.to_ascii_uppercase()).filter(|k| OUR_KEYS.contains(&k.as_str())).collect();
            if !clash.is_empty() {
                c.say("note", format!("It uses {}, and so does Hotwire. Change it in one of them.", clash.join(" and ")));
            }
        }
        for (id, m) in state.mods.iter().filter(|(id, m)| m.enabled && **id != entry.id) {
            if modstore::conflict(k.list, &entry.id, id) {
                c.say(
                    if version.is_some() { "note" } else { "warn" },
                    if version.is_some() { format!("It can't run together with {}, so that one is switched off.", m.name) } else { format!("It can't run together with {}.", m.name) },
                );
            }
        }
    }

    /// Looks inside each plugin. `sure`: the list knows exactly this file, on this engine.
    fn plugins(&self, source: &mut dyn Source, plugins: &[(usize, String)], wanted: &[String], sure: bool, c: &mut Checked) -> Result<()> {
        let inside: BTreeSet<String> = plugins.iter().map(|(_, to)| file_name(to)).collect();
        let hooked = !wanted.is_empty();
        let mains = plugins.iter().filter(|(_, to)| to.ends_with(".asi")).count();
        for (index, to) in plugins {
            let name = to.rsplit('/').next().unwrap_or(to);
            // A library beside an .asi isn't the mod: what's odd about it is a doubt, not an end.
            let main = mains == 0 || modstore::extension(Path::new(to)) == "asi";
            let against = if main && !sure { "bad" } else { "warn" };
            if !sure && main && STAND_INS.contains(&name.to_ascii_lowercase().as_str()) {
                c.say("bad", format!("{name} stands in for one of Windows' own files beside the engine. Hotwire only installs those when the mod list has them down for its engine."));
                continue;
            }
            let bytes = modstore::read_all(source, *index)?;
            let Some(p) = Plugin::read(&bytes) else {
                c.say(against, format!("{name} isn't a Windows plugin, or the file is damaged."));
                continue;
            };
            if let Some((_, game)) = OTHER_GAMES.iter().find(|(lib, _)| p.loads.contains_key(*lib)) {
                c.say("bad", format!("{name} is made for {game}."));
                continue;
            }
            if !p.x64 {
                c.say(against, format!("{name} is 32-bit, and Hotwire's engine only loads 64-bit plugins."));
                continue;
            }
            if p.dotnet {
                c.say(against, format!("{name} is a .NET script, which Hotwire's engine can't run."));
                continue;
            }
            if !hooked && p.other_engine() {
                c.say(against, format!("{name} is made for another engine: it waits for a mod loader Hotwire's engine doesn't have."));
                continue;
            }
            let missing: Vec<&str> =
                p.loads.keys().map(String::as_str).filter(|l| *l != "vicehook.dll" && !inside.contains(*l) && !self.beside(l) && !windows_has(l)).collect();
            if !missing.is_empty() {
                c.say("warn", format!("{name} needs {}, which isn't in the file or on this PC.", missing.join(", ")));
            }
            if let Some(uses) = p.loads.get("vicehook.dll")
                && let Some(hook) = self.vicehook()
            {
                let newer = uses.iter().filter(|f| !hook.gives.contains(*f)).count();
                if newer > 0 {
                    c.say("warn", format!("It needs a newer ViceHook than the one you have ({newer} of its functions aren't in yours). Update your mods first."));
                }
            }
        }
        Ok(())
    }

    fn beside(&self, library: &str) -> bool {
        let root = &self.layout.root;
        [root.clone(), root.join("plugins"), self.layout.mods_dir.clone()].iter().any(|d| d.join(library).is_file())
    }

    /// The ViceHook that runs now.
    fn vicehook(&self) -> Option<Plugin> {
        let dir = if modstore::hosted(&self.layout.root) { &self.layout.root } else { &self.layout.mods_dir };
        Plugin::read(&fs::read(dir.join("ViceHook.dll")).ok()?).filter(|p| !p.gives.is_empty())
    }
}

fn label(id: &str) -> String {
    match id {
        "vise" => "VISE",
        "vicehook" => "ViceHook",
        "kerosene" => "Kerosene",
        other => other,
    }
    .to_owned()
}

fn everything(source: &mut dyn Source) -> Vec<(usize, String)> {
    let names = source.names();
    let text = |p: PathBuf| p.to_string_lossy().replace('\\', "/");
    names.into_iter().enumerate().filter_map(|(i, n)| Some((i, n?))).filter(|(_, n)| matches!(modstore::extension(n).as_str(), "asi" | "dll")).map(|(i, n)| (i, text(n))).collect()
}

/// Looks at each file the player dropped.
pub fn check(layout: &mods::Layout, files: &[PathBuf], known: Option<&Known>) -> Result<Vec<Checked>> {
    fs::metadata(&layout.root).context("The engine's folder isn't there")?;
    Ok(files.iter().take(200).map(|f| Store::new(layout).check(f, known)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{modstore::Installed, mods::Layout};
    use std::io::Write;

    /// A tiny plugin: one section at 0x1000, with the given imports and exports.
    fn plugin(machine: u16, dotnet: bool, loads: &[(&str, &[&str])], gives: &[&str]) -> Vec<u8> {
        let mut body: Vec<u8> = vec![0; 20 * (loads.len() + 1) + 40];
        let rva = |body: &Vec<u8>| 0x1000 + body.len() as u32;
        let put = |body: &mut Vec<u8>, at: usize, v: u32| body[at..at + 4].copy_from_slice(&v.to_le_bytes());
        let text = |body: &mut Vec<u8>, t: &str| {
            let at = 0x1000 + body.len() as u32;
            body.extend(t.as_bytes());
            body.push(0);
            at
        };
        for (i, (dll, functions)) in loads.iter().enumerate() {
            let name = text(&mut body, dll);
            let hints: Vec<u32> = functions
                .iter()
                .map(|f| {
                    body.extend([0, 0]);
                    text(&mut body, f) - 2
                })
                .collect();
            let list = rva(&body);
            hints.iter().for_each(|h| body.extend((*h as u64).to_le_bytes()));
            body.extend([0; 8]);
            put(&mut body, i * 20, list);
            put(&mut body, i * 20 + 12, name);
        }
        let exports = 20 * (loads.len() + 1);
        let names: Vec<u32> = gives.iter().map(|g| text(&mut body, g)).collect();
        let list = rva(&body);
        names.iter().for_each(|n| body.extend(n.to_le_bytes()));
        put(&mut body, exports + 24, gives.len() as u32);
        put(&mut body, exports + 32, list);
        let mut out = vec![0u8; 0x200];
        let w16 = |o: &mut Vec<u8>, at: usize, v: u16| o[at..at + 2].copy_from_slice(&v.to_le_bytes());
        out[..2].copy_from_slice(b"MZ");
        put(&mut out, 0x3c, 0x40);
        out[0x40..0x44].copy_from_slice(b"PE\0\0");
        w16(&mut out, 0x44, machine);
        w16(&mut out, 0x46, 1);
        w16(&mut out, 0x54, 240);
        w16(&mut out, 0x58, 0x20b);
        let folders = 0x58 + 112;
        put(&mut out, folders, 0x1000 + exports as u32);
        put(&mut out, folders + 8, 0x1000);
        put(&mut out, folders + 14 * 8, if dotnet { 0x1000 } else { 0 });
        let section = 0x58 + 240;
        put(&mut out, section + 8, body.len() as u32);
        put(&mut out, section + 12, 0x1000);
        put(&mut out, section + 16, body.len() as u32);
        put(&mut out, section + 20, 0x200);
        out.extend(body);
        out
    }

    fn zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut w = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }

    fn says(c: &Checked, part: &str) -> bool {
        c.why.iter().any(|w| w.text.contains(part))
    }

    #[test]
    fn reads_what_a_plugin_loads_and_gives() {
        let p = Plugin::read(&plugin(0x8664, false, &[("KERNEL32.dll", &["Sleep"]), ("ViceHook.dll", &["a", "b"])], &["vise_plugin_init"])).unwrap();
        assert!(p.x64 && !p.dotnet);
        assert_eq!(p.loads["vicehook.dll"], ["a", "b"]);
        assert_eq!(p.loads["kernel32.dll"], ["Sleep"]);
        assert!(p.gives.contains("vise_plugin_init"));
        // Cut off or made up: no answer, and no crash.
        let whole = plugin(0x8664, false, &[("KERNEL32.dll", &["Sleep"])], &["x"]);
        for end in 0..whole.len() {
            let _ = Plugin::read(&whole[..end]);
        }
        for at in 0..whole.len() {
            let mut odd = whole.clone();
            odd[at] = 0xff;
            let _ = Plugin::read(&odd);
        }
        assert!(Plugin::read(b"not a plugin").is_none());
    }

    #[test]
    fn tells_what_fits_from_what_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fs::create_dir_all(d.join("engine/mods")).unwrap();
        let layout = Layout { root: d.join("engine"), loader_dir: d.join("engine"), mods_dir: d.join("engine/mods") };
        let look = |name: &str, data: &[u8]| {
            fs::write(d.join(name), data).unwrap();
            Store::new(&layout).check(&d.join(name), None)
        };
        let vise = plugin(0x8664, false, &[("KERNEL32.dll", &[])], &["vise_plugin_init"]);
        let hook = plugin(0x8664, false, &[("ViceHook.dll", &["spawn", "brandNew"])], &[]);

        let c = look("Cam.asi", &vise);
        assert_eq!((c.verdict, c.needs[0].id.as_str(), c.replaces), (Verdict::Fits, "vise", false), "{:?}", c.why);
        let c = look("Hook.asi", &hook);
        assert_eq!((c.verdict, c.needs[0].name.as_str()), (Verdict::Fits, "ViceHook"));
        // With a ViceHook that lacks a function it uses.
        fs::write(d.join("engine/mods/ViceHook.dll"), plugin(0x8664, false, &[], &["spawn"])).unwrap();
        let c = look("Hook.asi", &hook);
        assert!(c.verdict == Verdict::Unsure && c.needs.is_empty() && says(&c, "newer ViceHook"), "{:?}", c.why);
        // Starts by itself: it loads, but nobody says what for.
        assert_eq!(look("Plain.dll", &plugin(0x8664, false, &[], &["DllMain"])).verdict, Verdict::Unsure);
        assert_eq!(look("lib.luau", b"return 1").verdict, Verdict::Fits);

        for (name, data, why) in [
            ("v.dll", plugin(0x8664, false, &[], &["ModInfo", "victory_mod_query"]), "another engine"),
            ("l.dll", plugin(0x8664, false, &[], &["larp_mod_main"]), "another engine"),
            ("five.asi", plugin(0x8664, false, &[("ScriptHookV.dll", &[])], &[]), "GTA V"),
            ("old.asi", plugin(0x14c, false, &[], &[]), "32-bit"),
            ("net.dll", plugin(0x8664, true, &[], &[]), ".NET"),
            ("broken.asi", b"<html>404</html>".to_vec(), "damaged"),
            ("dxgi.dll", plugin(0x8664, false, &[], &["CreateDXGIFactory"]), "Windows' own"),
            ("pack.7z", vec![1], ".7z"),
            ("big.rpf", vec![1], ".rpf"),
            ("save.txt", vec![1], "isn't a mod file"),
        ] {
            let c = look(name, &data);
            assert!(c.verdict == Verdict::No && c.why.len() == 1 && says(&c, why), "{name}: {:?}", c.why);
        }
        // A library beside an .asi doesn't decide.
        zip(&d.join("two.zip"), &[("two.asi", &vise), ("old.dll", &plugin(0x14c, false, &[], &[])), ("setup.exe", b"MZ")]);
        let c = Store::new(&layout).check(&d.join("two.zip"), None);
        assert!(c.verdict == Verdict::Unsure && says(&c, "setup.exe"), "{:?}", c.why);
        // Another engine's Kerosene, and the right one.
        zip(&d.join("k.zip"), &[("victory/Kerosene.asi", &vise)]);
        assert!(says(&Store::new(&layout).check(&d.join("k.zip"), None), "another engine"));
        zip(&d.join("k2.zip"), &[("mods/Kerosene.asi", b"KEROSENE-VERSION:0.15.7-alpha:"), ("bin/xinput1_4.dll", b"x")]);
        let c = Store::new(&layout).check(&d.join("k2.zip"), None);
        assert!(c.kerosene && c.version == "0.15.7-alpha" && c.verdict == Verdict::Fits);
        // Looking changes nothing.
        assert_eq!(fs::read_dir(d.join("engine")).unwrap().count(), 1);
    }

    #[test]
    fn the_list_knows_a_file_by_its_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        fs::create_dir_all(d.join("engine/mods")).unwrap();
        let layout = Layout { root: d.join("engine"), loader_dir: d.join("engine"), mods_dir: d.join("engine/mods") };
        let store = Store::new(&layout);
        let file = d.join("speedo.dll");
        fs::write(&file, plugin(0x8664, false, &[], &["DllMain"])).unwrap();
        let sha = modstore::hash_file(&file).unwrap();
        let version = |v: &str, sha: &str, build: &str| {
            serde_json::json!({"version": v, "released": format!("2026-12-0{v}"), "builds": {build: "untested"}, "install": [{"from": "speedo.dll", "to": "{mods}/"}],
                "asset": {"url": "https://github.com/a/b/releases/download/1/speedo.dll", "sha256": sha, "size": 3}})
        };
        let list = |build: &str| {
            List::parse(
                &serde_json::to_vec(&serde_json::json!({"schema": 1, "mods": [
                    {"id": "speedo", "name": "Speedo", "author": "Someone", "summary": {"en": "Shows your speed."}, "conflicts": ["gauge"],
                     "versions": [version("1", &sha, build), version("2", &"0".repeat(64), build)]},
                    {"id": "gauge", "name": "Gauge", "versions": []}]}))
                .unwrap(),
            )
            .unwrap()
        };
        let l = list(modstore::BUILD);
        let cards = modstore::cards(&l, &Default::default());
        let c = store.check(&file, Some(&Known { list: &l, cards: &cards }));
        assert_eq!((c.verdict, c.name.as_str(), c.version.as_str(), c.about.as_str()), (Verdict::Fits, "Speedo", "1", "Shows your speed."), "{:?}", c.why);
        let other = list("larpcity");
        let c = store.check(&file, Some(&Known { list: &other, cards: &modstore::cards(&other, &Default::default()) }));
        assert!(c.verdict == Verdict::Unsure && says(&c, "other engines"), "{:?}", c.why);
        let c = store.check(&file, None);
        assert!(c.verdict == Verdict::Unsure && c.name == "speedo", "{:?}", c.why);

        // Put in the mods folder by hand, it's known there too; another copy only by its name.
        fs::copy(&file, d.join("engine/mods/speedo.dll")).unwrap();
        let a = &store.addons(Some(&l))[0];
        assert_eq!((a.name.as_str(), a.version.as_str(), a.update.as_deref()), ("Speedo", "1", Some("2")));
        mods::set_enabled(&layout, "speedo.dll", false).unwrap();
        fs::write(d.join("engine/mods/speedo.dll.off"), b"other").unwrap();
        let a = &store.addons(Some(&l))[0];
        assert_eq!((a.name.as_str(), a.version.as_str(), a.enabled, a.update.is_none()), ("Speedo", "", false, true));
        mods::remove(&layout, "speedo.dll").unwrap();
        fs::copy(&file, d.join("engine/mods/speedo.dll")).unwrap();

        // Added, it's that mod, with its updates, and the one it can't run with goes off.
        let mut state = State::default();
        state.mods.insert("gauge".into(), Installed { name: "Gauge".into(), enabled: true, ..Installed::default() });
        fs::create_dir_all(d.join("engine/hotwire-mods")).unwrap();
        fs::write(d.join("engine/hotwire-mods/installed.json"), serde_json::to_vec(&state).unwrap()).unwrap();
        assert!(says(&store.check(&file, Some(&Known { list: &l, cards: &cards })), "Gauge, so that one is switched off"));
        store.import(&file, Some(&l)).unwrap();
        let view = store.view(Some(&l), false).unwrap();
        let (gauge, speedo) = (&view[0], &view[1]);
        assert!(!gauge.enabled && speedo.enabled && !speedo.own_file && speedo.id == "speedo");
        assert_eq!((speedo.about.as_str(), speedo.update.as_deref()), ("Shows your speed.", Some("2")));
        assert!(d.join("engine/mods/speedo.dll").is_file());
        // The one that was there by hand made room.
        assert!(store.addons(Some(&l)).is_empty());
    }

    /// Looks at real downloads in `HOTWIRE_LIVE_FILES` (never runs them) with the real list.
    #[test]
    #[ignore = "goes online"]
    fn live_check() {
        let Ok(files) = std::env::var("HOTWIRE_LIVE_FILES") else { return };
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout { root: dir.path().to_owned(), loader_dir: dir.path().to_owned(), mods_dir: dir.path().join("mods") };
        let list = modstore::load_list(dir.path(), true).unwrap();
        let cards = modstore::cards(&list, &modstore::load_reports(dir.path()));
        for known in [Some(&Known { list: &list, cards: &cards }), None] {
            println!("== {}", if known.is_some() { "with the list" } else { "the files alone" });
            for f in files.split(',') {
                let c = Store::new(&layout).check(Path::new(f), known);
                println!("{:?} {} {} | {}", c.verdict, c.name, c.version, c.why.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" / "));
            }
        }
    }
}
