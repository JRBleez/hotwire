//! Hotwire: the Picture row (Console, Sharp, Pro). A level is a set of the title's own detail
//! settings (`larp_game::hotwire_picture`, shared with the launcher); choosing one writes each
//! to settings.ini through the menu's own `change`, so they apply at once as if set by hand.

use larp_game::hotwire_picture::{self as picture, LEVELS, Level};
use larp_overlay::settings::Control;

use super::{Action, State, change};

/// The text of option `key`'s choice now (`default` for the title's own).
fn now(s: &State, key: &str) -> &'static str {
    s.opts.iter().find(|o| o.def.key == key).and_then(|o| o.wanted.map(|i| o.def.choices[i].text)).unwrap_or("default")
}

fn current(s: &State) -> Option<&'static Level> {
    picture::current(|key| now(s, key))
}

pub(super) fn changed(s: &State) -> bool {
    current(s).is_none_or(|l| l.id != "console")
}

pub(super) fn control(s: &State) -> Control {
    match current(s) {
        Some(level) => {
            let index = LEVELS.iter().position(|l| l.id == level.id).unwrap_or(0);
            Control::Stepper { value: level.label.to_owned(), index, count: LEVELS.len() }
        }
        None => Control::Stepper { value: "Custom".to_owned(), index: 0, count: LEVELS.len() },
    }
}

/// Puts `level` in place: its value for each of its settings, the title's own for the rest.
fn apply(s: &mut State, level: &Level) {
    for key in picture::keys() {
        let Some(o) = s.opts.iter().position(|o| o.def.key == key) else { continue };
        let want = picture::value(level, key);
        let pick = (want != "default").then(|| s.opts[o].def.choices.iter().position(|c| c.text == want)).flatten();
        if want != "default" && pick.is_none() {
            tracing::warn!(key, want, "hotwire: picture level asks for a choice this setting doesn't have");
            continue;
        }
        change::change(s, o, pick);
    }
    tracing::info!(level = level.id, "hotwire: picture level set from the F10 menu");
    if s.menu.status.as_ref().is_none_or(|st| !st.problem) {
        s.menu.report(Ok(()), &format!("Picture: {}.", level.label));
    }
}

pub(super) fn edit(s: &mut State, action: Action) -> bool {
    let at = current(s).and_then(|l| LEVELS.iter().position(|x| x.id == l.id));
    let next = match action {
        Action::Step(d) => match at {
            Some(i) => i.saturating_add_signed(d as isize).min(LEVELS.len() - 1),
            None => 0,
        },
        Action::Press => at.map_or(0, |i| (i + 1) % LEVELS.len()),
        Action::Reset => 0,
        _ => return false,
    };
    if at == Some(next) {
        return false;
    }
    apply(s, &LEVELS[next]);
    true
}
