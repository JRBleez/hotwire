//! Build a picture and its row-to-item map together, only on changes.

use super::*;
use catalog::Kind;
use change::{Steps, default_value, effective, waits_for_start};
use larp_game::settings::{Target as OptionTarget, When};
use larp_overlay::{KeyHint, settings::{Control, Info, PadLook, Row, Setting, Tag, Tip}};

pub(super) fn refresh(s: &mut State, now: Instant, mut dirty: bool) {
    let playstation = crate::modules::gameinput::playstation_connected();
    dirty |= std::mem::replace(&mut s.menu.playstation, playstation) != playstation;
    let look = crate::modules::gameinput::pad_look_playstation();
    dirty |= std::mem::replace(&mut s.menu.pad_look_ps, look) != look;
    let pad = matches!(crate::modules::gameinput::last_input(),
        Some(crate::modules::gameinput::LastInput::Pad | crate::modules::gameinput::LastInput::PlayStationPad));
    dirty |= std::mem::replace(&mut s.menu.pad, pad) != pad;
    let generation = overlay::advisor::generation();
    if s.menu.sampled.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(500)) {
        let stats = overlay::settings_stats();
        dirty |= stats != s.menu.stats;
        s.menu.stats = stats;
        let frame_gen = larp_gpu::dlssfg::live();
        dirty |= frame_gen != s.menu.frame_gen;
        s.menu.frame_gen = frame_gen;
        s.menu.sampled = Some(now);
    }
    if !dirty && generation == s.menu.limiter_seen {
        return;
    }
    s.menu.limiter_seen = generation;
    let view = build(s);
    if s.menu.shown.as_ref() != Some(&view) {
        overlay::show_settings(view.clone());
        s.menu.shown = Some(view);
    }
}

fn visible(s: &State, item: Item) -> bool {
    if let Item::Control(id) = item {
        return hotwire_game::visible(id);
    }
    let Item::Option(key) = item else { return true };
    option(s, key).is_some() && catalog::usable(key) && catalog::relevant(key, &|k| {
        option(s, k).and_then(|opt| effective(s, opt)).unwrap_or_default()
    })
}

pub(super) fn build(s: &mut State) -> SettingsView {
    let page = s.menu.page;
    let mut rows = Vec::new();
    let mut items = Vec::new();
    if Tab::ALL[page] == Tab::DualSense && !s.menu.playstation {
        rows.push(Row::Heading { title: catalog::FOR_PLAYSTATION.into(), note: None, major: false });
        items.push(None);
    }
    for group in catalog::groups(Tab::ALL[page]) {
        let mut entries = group.items.iter().copied().filter(|&item| visible(s, item)).peekable();
        if entries.peek().is_none() && !group.major {
            continue;
        }
        if !group.title.is_empty() {
            rows.push(Row::Heading {
                title: group.title.into(),
                note: group.note.map(str::to_owned),
                major: group.major,
            });
            items.push(None);
        }
        for item in entries {
            rows.push(Row::Setting(setting(s, item)));
            items.push(Some(item));
        }
    }

    let selected = s.menu.selected().and_then(|item| items.iter().position(|&i| i == Some(item)))
        .or_else(|| items.iter().position(Option::is_some)).unwrap_or_default();
    let item = items.get(selected).copied().flatten();
    s.menu.positions[page].item = item;
    s.menu.items = items;
    let section = catalog::section(page);
    let tabs = catalog::SECTIONS[section];
    let tip = s.menu.help.and_then(|(item, _)| {
        let row = s.menu.items.iter().position(|&i| i == Some(item))?;
        let tip = tips::tip(item)?;
        let facts = tip.facts.iter().map(|&(label, value)| (label.into(), value.into())).collect();
        Some(Tip { row, text: tip.text.into(), facts })
    });
    let mut view = SettingsView {
        version: overlay::version().into(),
        tabs: catalog::SECTIONS.iter().map(|tabs| tabs[0].name().to_owned()).collect(),
        tab: section,
        inner: if tabs.len() > 1 { tabs.iter().map(|t| t.inner_name().to_owned()).collect() } else { Vec::new() },
        inner_tab: catalog::inner(page),
        lead: Tab::ALL[page].lead().into(),
        waiting: waiting(s),
        close: if s.menu.pad { pad_name(s, "B", "Circle") } else { "Esc" }.into(),
        tip,
        limiter: overlay::advisor::latest().and_then(|d| d.limiter()),
        fps: s.menu.stats.0,
        vram: s.menu.stats.1.clone(),
        selected,
        scroll: s.menu.positions[page].scroll,
        info: item.map(|i| info(s, i)).unwrap_or_default(),
        status: s.menu.status.clone().or_else(|| item.and_then(|i| status(s, i))),
        hints: hints(s, item),
        hover: s.menu.hover,
        rows,
    };
    view.scroll = view.scroll.min(view.scroll_most());
    if std::mem::take(&mut s.menu.reveal) && item.is_some() {
        view.scroll = view.scroll_to(selected);
    }
    s.menu.positions[page].scroll = view.scroll;
    view
}

/// How many saved changes the next start brings, on every page.
fn waiting(s: &State) -> usize {
    Tab::ALL.iter().flat_map(|&tab| catalog::groups(tab)).flat_map(|g| g.items).filter(|&&item| match item {
        Item::Option(key) => option(s, key).is_some_and(|opt| {
            !opt.def.at_launch() && opt.env.is_none() && waits_for_start(s, opt, opt.wanted)
        }),
        Item::Control(id) if hotwire_game::is(id) => hotwire_game::waits(id),
        Item::Control(id) => controls::waits_for_start(id, None),
        Item::Pad(_) => false,
    }).count()
}

fn pad_name(s: &State, xbox: &'static str, playstation: &'static str) -> &'static str {
    if s.menu.pad_look_ps { playstation } else { xbox }
}

/// The keys, or the buttons while a controller is used, for what `item` can do.
fn hints(s: &State, item: Option<Item>) -> Vec<KeyHint> {
    let hint = |keys: &[&str], action: &str| KeyHint {
        keys: keys.iter().map(|k| (*k).into()).collect(),
        action: action.into(),
    };
    if s.menu.pad_rebind.is_some() {
        return vec![hint(&["Esc"], "Cancel")];
    }
    if s.menu.rebind.is_some() {
        return vec![hint(&["Esc"], "Cancel"), hint(&["Delete"], "Clear")];
    }
    let pad = s.menu.pad;
    let name = |xbox, playstation| pad_name(s, xbox, playstation);
    let mut hints = vec![if pad { hint(&[name("LB", "L1"), name("RB", "R1")], "Page") } else { hint(&["Tab"], "Page") }];
    if catalog::SECTIONS[catalog::section(s.menu.page)].len() > 1 {
        hints.push(if pad { hint(&[name("LT", "L2"), name("RT", "R2")], "Tab") } else { hint(&["Q", "E"], "Tab") });
    }
    let Some(item) = item else { return hints };
    let row = setting(s, item);
    match row.control {
        Control::Fixed(_) => {}
        Control::Button(_) | Control::Key { .. } | Control::Pad { .. } => {
            hints.push(hint(&[if pad { name("A", "Cross") } else { "Enter" }], "Choose"));
        }
        _ => hints.push(if pad { hint(&["D-pad"], "Change") } else { hint(&["Left", "Right"], "Change") }),
    }
    if row.help {
        hints.push(hint(&[if pad { name("X", "Square") } else { "H" }], "What's this?"));
    }
    if info(s, item).reset {
        hints.push(hint(&[if pad { name("Y", "Triangle") } else { "R" }], "Reset"));
    }
    hints
}

fn value(opt: &Opt, number: Option<f64>) -> String {
    let Some(v) = number else {
        return if opt.def.page == larp_game::settings::Page::Controller { change::default_text(opt) } else { "Game".into() };
    };
    if let Some(c) = opt.def.choices.iter().find(|c| (c.value - v).abs() < 1e-4) {
        return catalog::choice(opt.def.key, c.text).into_owned();
    }
    if opt.def.target == OptionTarget::ColorFilter {
        return format!("{v:.0}%");
    }
    if opt.def.target == OptionTarget::PanelScale {
        return format!("{:.0}%", v * 100.0);
    }
    opt.number(v).replace('x', "×")
}

/// A trigger's own strength that is not chosen: it goes with Trigger strength.
const FOLLOWS: &str = "Match trigger strength";

fn follows(s: &State, opt: &Opt) -> bool {
    opt.env.is_none()
        && s.menu.shown_index(Item::Option(opt.def.key)).or(opt.wanted).is_none()
        && catalog::follows_trigger_strength(opt.def)
}

fn shown_value(s: &State, opt: &Opt, number: Option<f64>) -> String {
    if framegen::is_auto(s, opt) { framegen::auto_label(&s.menu.frame_gen) } else { value(opt, number) }
}

fn setting(s: &State, item: Item) -> Setting {
    let pending = s.menu.shown_index(item);
    let help = tips::tip(item).is_some();
    match item {
        Item::Option(key) => {
            let opt = option(s, key).unwrap();
            let def = opt.def;
            let current = effective(s, opt);
            let control = if matches!(def.target, OptionTarget::OutputSize { .. }) {
                let (w, h) = output();
                Control::Fixed(if w == 0 { value(opt, current) } else { format!("{w}×{h}") })
            } else if opt.env.is_some() || opt.held().is_some() {
                Control::Fixed(shown_value(s, opt, current))
            } else {
                let steps = Steps::option(s, opt);
                let index = steps.at.unwrap_or_default();
                let count = steps.order.len();
                match catalog::kind(def) {
                    Kind::Fixed => Control::Fixed(value(opt, current)),
                    Kind::Switch => Control::Switch(current.is_some_and(|v| v != 0.0)),
                    Kind::Slider => Control::Slider {
                        value: value(opt, current),
                        fraction: index as f32 / count.saturating_sub(1).max(1) as f32,
                    },
                    Kind::Stepper => Control::Stepper { value: shown_value(s, opt, current), index, count },
                }
            };
            let saved = change::chosen(s, opt);
            let tag = if let Some(text) = framegen::report(s, key).tag {
                Some(Tag { text, warn: true })
            } else if opt.env.is_some() && !def.at_launch() {
                Some("Environment".into())
            } else if opt.held().is_some() {
                Some("Raw reflections".into())
            } else if waits_for_start(s, opt, saved) {
                Some(waits_tag())
            } else if follows(s, opt) {
                // Its slider has only room for a number.
                Some(FOLLOWS.into())
            } else {
                None
            };
            let changed = opt.env.is_none() && saved.is_some_and(|i| {
                default_value(s, opt).is_none_or(|v| (def.choices[i].value - v).abs() >= 1e-4)
            });
            Setting { label: catalog::words(key).label.into(), control, tag, changed, help }
        }
        Item::Control(id) if hotwire_game::is(id) => Setting {
            label: hotwire_game::words(id).0.into(),
            control: hotwire_game::control(id, s.menu.armed && s.menu.selected() == Some(item)),
            tag: hotwire_game::waits(id).then(waits_tag),
            changed: hotwire_game::changed(id),
            help,
        },
        Item::Control(id) => {
            if let Some((_, value)) = controls::fixed(id) {
                return Setting {
                    label: controls::words(id).0.into(),
                    control: Control::Fixed(value.into()),
                    tag: Some("Environment".into()),
                    changed: false,
                    help,
                };
            }
            let listening = s.menu.rebind.as_ref().is_some_and(|rb| id == Id::Bind(rb.control_idx));
            let control = if id == Id::ResetDefaults && s.menu.armed {
                Control::Button("Press again to reset".into())
            } else if id == Id::Picture {
                super::hotwire_picture::control(s)
            } else {
                controls::control(id, pending, listening)
            };
            let changed = if id == Id::Picture { super::hotwire_picture::changed(s) } else { !controls::is_default(id) };
            let tag = controls::waits_for_start(id, pending).then(waits_tag);
            Setting { label: controls::words(id).0.into(), control, tag, changed, help }
        }
        Item::Pad(at) => {
            let label = catalog::pad_words(at).label.into();
            let layout = change::Layout::read(s);
            let Some(a) = change::pad_action(at) else {
                let text = if s.menu.armed { "Press again to reset" } else { "Reset" };
                return Setting { label, control: Control::Button(text.into()), tag: None, changed: layout.any_moved(), help };
            };
            // The buttons that do the action, as a key row shows its keys.
            let listening = s.menu.pad_rebind.as_ref().is_some_and(|p| p.at == at);
            let look = if s.menu.pad_look_ps { PadLook::PlayStation } else { PadLook::Xbox };
            let control = Control::Pad { buttons: layout.pressing(&a), look, listening };
            Setting { label, control, tag: None, changed: layout.moved(&a), help }
        }
    }
}

fn waits_tag() -> Tag {
    Tag { text: "After restart".into(), warn: true }
}

fn fixed_info(title: &str, about: &str, var: &str) -> Info {
    Info {
        title: title.into(),
        about: format!("{about} The environment variable {var} fixes this value."),
        ..Info::default()
    }
}

fn info(s: &State, item: Item) -> Info {
    let report = match item {
        Item::Option(key) => framegen::report(s, key),
        Item::Control(_) | Item::Pad(_) => Default::default(),
    };
    let mut facts = Vec::new();
    let (title, about, applies, default, reset) = match item {
        Item::Option(key) => {
            let opt = option(s, key).unwrap();
            let words = catalog::words(key);
            if opt.def.at_launch() {
                return Info { title: words.label.into(), about: words.about.into(), ..Info::default() };
            }
            if opt.env.is_some() && let Some(var) = opt.def.env {
                let facts = framegen::facts(s, key);
                return Info { notice: report.notice, facts, ..fixed_info(words.label, words.about, var) };
            }
            if let Some(why) = opt.held() {
                return Info {
                    title: words.label.into(), about: words.about.into(), notice: Some(why.into()), ..Info::default()
                };
            }
            let applies = match opt.when(s.live) {
                When::Now => "Now",
                When::Reset => "Now, the picture resets once",
                When::Start(_) => "After a restart",
            };
            facts = framegen::facts(s, key);
            let default = if key == framegen::GENERATOR {
                framegen::auto_label(&s.menu.frame_gen)
            } else {
                value(opt, default_value(s, opt))
            };
            let reset = change::chosen(s, opt).is_some();
            (words.label, words.about.to_owned(), report.applies.unwrap_or(applies), default, reset)
        }
        Item::Control(id) if hotwire_game::is_switch(id) => {
            let (label, about) = hotwire_game::words(id);
            (label, about.into(), "After a restart", hotwire_game::default_text(id).into(), hotwire_game::changed(id))
        }
        Item::Control(id) => {
            let (label, about) = controls::words(id);
            if let Some((var, _)) = controls::fixed(id) {
                return fixed_info(label, about, var);
            }
            if id == Id::ResetDefaults || id == Id::Picture || hotwire_game::is(id) {
                return Info { title: label.into(), about: about.into(), ..Info::default() };
            }
            let applies = if controls::next_start(id) { "After a restart" } else { "Now" };
            let reset = s.menu.shown_index(item).is_some() || !controls::is_default(id);
            (label, about.into(), applies, controls::default_text(id), reset)
        }
        Item::Pad(at) => {
            let words = catalog::pad_words(at);
            let Some(a) = change::pad_action(at) else {
                return Info { title: words.label.into(), about: words.about.into(), ..Info::default() };
            };
            let default = crate::modules::gameinput::remap::name(a.button).to_owned();
            (words.label, words.about.to_owned(), "Now", default, change::Layout::read(s).moved(&a))
        }
    };
    facts.insert(0, ("Applies".into(), applies.into()));
    facts.push(("Default".into(), default));
    Info { title: title.into(), notice: report.notice, about, facts, reset }
}

pub(super) fn status(s: &State, item: Item) -> Option<Status> {
    let text = match item {
        Item::Control(_) if s.menu.rebind.is_some() => "Press a key or Mouse1 to Mouse5.".into(),
        Item::Control(id) if id == Id::Picture || hotwire_game::is(id) => return None,
        Item::Control(_) => controls::active().err()?.to_owned(),
        Item::Pad(_) if s.menu.pad_rebind.is_some() => "Press a controller button within 5 seconds. Esc cancels.".into(),
        Item::Pad(_) if !crate::mouselook::pad_screens_supported() => {
            "Button remapping is not active on this game version. Your choices are saved.".into()
        }
        Item::Pad(_) => return None,
        Item::Option(key) => {
            let opt = option(s, key)?;
            // Whatever the next start will do: this run needs one.
            if opt.def.target == OptionTarget::RawReflections && larp_gpu::rrraw::overdue() {
                return Some(Status { text: larp_gpu::rrraw::status(), problem: true });
            }
            if s.manager.is_none() && opt.def.target.in_block() && !opt.def.at_launch() {
                return Some(Status {
                    text: "This game build cannot apply this setting.".into(),
                    problem: true,
                });
            }
            if framegen::report(s, key).blocked && s.menu.frame_gen.running.is_none() {
                return Some(Status { text: "Frame generation is not running.".into(), problem: true });
            }
            if waits_for_start(s, opt, opt.wanted) {
                let running = opt.running.map(|i| opt.def.choices[i].value).or_else(|| default_value(s, opt));
                format!("This run: {}", value(opt, running))
            } else {
                crate::settings::ours_status(opt.def)
            }
        }
    };
    (!text.is_empty()).then_some(Status { text, problem: false })
}
