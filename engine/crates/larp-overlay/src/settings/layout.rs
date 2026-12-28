//! Coordinates are in panel units. List rows stay in content coordinates
//! until visible_rows translates them for both drawing and pointer input.
//!
//! Hotwire's own layout: the pages in a sidebar, as the launcher has them, with the live
//! numbers under them; the open page's rows; and a card about the chosen one.

use super::{Control, Info, Row, Setting, SettingsView, Target, SIZE};
use crate::text::{fit, measure, wrap, Face, TextStyle};
use crate::{widgets, Point, Rect};

pub(super) const EDGE: f32 = 22.0;
pub(super) const PANEL: Rect = Rect::new(0.0, 0.0, SIZE.width, SIZE.height);
const FOOT_HEIGHT: f32 = 50.0;
pub(super) const FOOT: Rect = Rect::new(0.0, SIZE.height - FOOT_HEIGHT, SIZE.width, FOOT_HEIGHT);
pub(super) const SIDEBAR: Rect = Rect::new(0.0, 0.0, 202.0, SIZE.height - FOOT_HEIGHT);
pub(super) const LOGO: Rect = Rect::new(EDGE, 20.0, 42.0, 42.0);
/// The live numbers, at the foot of the sidebar.
pub(super) const STATS: Rect = Rect::new(12.0, FOOT.y - 158.0, 180.0, 144.0);
pub(super) const CLOSE: Rect = Rect::new(SIZE.width - EDGE - 104.0, 16.0, 104.0, 36.0);
pub(super) const TITLE: TextStyle = TextStyle::new(Face::Heading, 18.0);
pub(super) const PAGE: TextStyle = TextStyle::new(Face::Heading, 25.0);
pub(super) const NAV: TextStyle = TextStyle::new(Face::SemiBold, 15.5);
pub(super) const INNER_TAB: TextStyle = TextStyle::new(Face::SemiBold, 14.5);
pub(super) const GROUP: TextStyle = TextStyle::new(Face::Bold, 12.5);
pub(super) const NOTE: TextStyle = TextStyle::new(Face::Regular, 14.0);
pub(super) const VALUE: TextStyle = TextStyle::new(Face::SemiBold, 15.5);
pub(super) const BODY: TextStyle = TextStyle::new(Face::Regular, 14.5);
pub(super) const FOOTER: TextStyle = TextStyle::new(Face::SemiBold, 14.0);
pub(super) const RESET: &str = "Reset to default";
pub(super) const RESTART: &str = "Restart now";

/// The pages' buttons in the sidebar.
pub(super) fn tabs(view: &SettingsView) -> impl Iterator<Item = (usize, Rect)> + '_ {
    const PITCH: f32 = 41.0;
    (0..view.tabs.len()).map(|i| (i, Rect::new(12.0, 86.0 + i as f32 * PITCH, 180.0, 38.0)))
}

const INNER_TOP: f32 = 84.0;
const INNER_PAD: f32 = 4.0;

/// The tabs inside the open page.
pub(super) fn inner(view: &SettingsView) -> impl Iterator<Item = (usize, Rect)> + '_ {
    let mut x = LIST_X + INNER_PAD * 2.0;
    view.inner.iter().enumerate().map(move |(i, name)| {
        let rect = Rect::new(x, INNER_TOP + INNER_PAD, measure(name, INNER_TAB) + 36.0, 32.0);
        x = rect.right();
        (i, rect)
    })
}

/// What stands around them.
pub(super) fn inner_bar(view: &SettingsView) -> Option<Rect> {
    let right = inner(view).last()?.1.right();
    let x = LIST_X + INNER_PAD;
    Some(Rect::new(x, INNER_TOP, right + INNER_PAD - x, 40.0))
}

const CARD_WIDTH: f32 = 292.0;
const SIDE: f32 = SIZE.width - EDGE - CARD_WIDTH;
pub(super) const INSET: f32 = 18.0;
pub(super) const INNER: f32 = CARD_WIDTH - 2.0 * INSET;
pub(super) const LIST_X: f32 = 218.0;
const LIST_WIDTH: f32 = SIDE - 24.0 - LIST_X;
const RIGHT: f32 = LIST_X + LIST_WIDTH - 14.0;
const VALUE_RIGHT: f32 = RIGHT - 6.0;
const VALUE_GAP: f32 = 13.0;
const ROW_HEIGHT: f32 = 44.0;
const BUTTON_HEIGHT: f32 = 34.0;
const CONTROL_WIDTH: f32 = 232.0;
pub(super) const LABEL_X: f32 = LIST_X + 16.0;
pub(super) const NOTE_HEIGHT: f32 = 20.0;

/// The rows' part of the panel: lower while the page has tabs of its own.
pub(super) fn list_rect(view: &SettingsView) -> Rect {
    let top = if view.inner.is_empty() { 86.0 } else { 134.0 };
    Rect::new(LIST_X, top, LIST_WIDTH, FOOT.y - top)
}

pub(super) fn track(view: &SettingsView) -> Rect {
    let list = list_rect(view);
    Rect::new(list.right() + 2.0, list.y, 12.0, list.height)
}

pub(super) struct List {
    rows: Vec<Line>,
    area: Rect,
    track: Rect,
    pub most: f32,
    pub scroll: f32,
}

pub(super) struct Line {
    rect: Rect,
    reveal_from: usize,
    pub notes: Vec<String>,
    pub title_middle: f32,
    pub note_top: f32,
}

impl List {
    pub fn new(view: &SettingsView) -> Self {
        let area = list_rect(view);
        let mut top = 2.0;
        let mut rows = Vec::with_capacity(view.rows.len());
        let mut reveal_from = 0;
        for (index, row) in view.rows.iter().enumerate() {
            // A section heading and its first group can be consecutive.
            if index > 0 && matches!(view.rows[index - 1], Row::Setting(_)) {
                reveal_from = index;
            }
            let mut notes = Vec::new();
            let (mut title_middle, mut note_top) = (0.0, 0.0);
            let height = match row {
                Row::Setting(_) => ROW_HEIGHT,
                Row::Heading { major, note, .. } => {
                    top += if *major { 22.0 } else if index == 0 { 0.0 } else { 14.0 };
                    let (offset, title_height, after) = if *major { (17.0, 24.0, 4.0) } else { (3.0, 20.0, 4.0) };
                    title_middle = offset + title_height / 2.0;
                    note_top = offset + title_height + after;
                    let mut height = note_top;
                    if let Some(note) = note {
                        notes = wrap(note, NOTE, RIGHT - LABEL_X, 8);
                        height += notes.len() as f32 * NOTE_HEIGHT + 6.0;
                    }
                    height
                }
            };
            let rect = Rect::new(area.x, top, area.width, height);
            rows.push(Line { rect, reveal_from, notes, title_middle, note_top });
            top = rect.bottom();
        }
        let most = (top + 14.0 - area.height).max(0.0);
        Self { rows, area, track: track(view), most, scroll: view.scroll.clamp(0.0, most) }
    }

    pub fn visible_rows(&self) -> impl Iterator<Item = (usize, Rect, &Line)> {
        self.rows.iter().enumerate()
            .skip_while(|(_, line)| line.rect.bottom() <= self.scroll)
            .take_while(|(_, line)| line.rect.y < self.scroll + self.area.height)
            .map(|(i, line)| (i, Rect { y: self.area.y + line.rect.y - self.scroll, ..line.rect }, line))
    }

    pub fn scroll_to(&self, index: usize) -> f32 {
        let Some(line) = self.rows.get(index) else { return self.scroll };
        if line.reveal_from == 0 {
            return 0.0;
        }
        let top = self.rows[line.reveal_from].rect.y - 40.0;
        let bottom = line.rect.bottom() + 20.0 - self.area.height;
        self.scroll.min(top).max(bottom).clamp(0.0, self.most)
    }

    pub fn thumb(&self) -> Option<Rect> {
        if self.most <= 0.0 {
            return None;
        }
        let height = (self.track.height * self.area.height / (self.area.height + self.most)).max(24.0);
        let y = self.track.y + self.scroll / self.most * (self.track.height - height);
        Some(Rect::new(self.track.center().x - 2.0, y, 4.0, height))
    }

    pub fn scroll_at(&self, at: Point) -> f32 {
        let Some(thumb) = self.thumb() else { return 0.0 };
        let first = self.track.y + thumb.height / 2.0;
        let last = self.track.bottom() - thumb.height / 2.0;
        let fraction = (at.y - first) / (last - first);
        fraction.clamp(0.0, 1.0) * self.most
    }
}

pub(super) fn control_rect(control: &Control, middle: f32) -> Rect {
    let place = |x: f32, width, height| Rect::new(x - width, middle - height / 2.0, width, height);
    match control {
        Control::Switch(_) => place(VALUE_RIGHT, 46.0, 26.0),
        // Reserve the widest readout so the track stays put during a drag.
        Control::Slider { .. } => place(VALUE_RIGHT - measure("4000 nits", VALUE).ceil() - VALUE_GAP, 164.0, 24.0),
        Control::Key { text, .. } => {
            place(RIGHT, (measure(text, VALUE) + 24.0).clamp(120.0, CONTROL_WIDTH), BUTTON_HEIGHT)
        }
        Control::Pad { buttons, look, listening } => {
            let inside = if *listening || buttons.is_empty() {
                measure(pad_text(buttons, *listening), VALUE)
            } else {
                crate::pad::row_width(buttons, *look, PAD_ICON, PAD_GAP)
            };
            place(RIGHT, (inside + 24.0).clamp(120.0, CONTROL_WIDTH), BUTTON_HEIGHT)
        }
        Control::Button(text) => place(RIGHT, button_width(text), BUTTON_HEIGHT),
        _ => place(RIGHT, CONTROL_WIDTH, BUTTON_HEIGHT),
    }
}

/// How high a button's picture is in a [`Control::Pad`], and the room between two.
pub(super) const PAD_ICON: f32 = 26.0;
pub(super) const PAD_GAP: f32 = 5.0;

/// What a [`Control::Pad`] says instead of pictures.
pub(super) fn pad_text(buttons: &[u8], listening: bool) -> &'static str {
    if listening {
        "Press a button"
    } else if buttons.is_empty() {
        "None"
    } else {
        ""
    }
}

fn button_width(text: &str) -> f32 {
    (measure(text, VALUE) + 28.0).min(CONTROL_WIDTH)
}

pub(super) fn slider_value(track: Rect) -> Rect {
    let x = track.right() + VALUE_GAP;
    Rect::new(x, track.y, VALUE_RIGHT - x, track.height)
}

pub(super) const TAG: TextStyle = TextStyle::new(Face::SemiBold, 12.5);
pub(super) const LABEL: TextStyle = TextStyle::new(Face::Regular, 15.5);

pub(super) struct Label {
    pub text: String,
    /// The "?".
    pub help: Option<Rect>,
    pub dot: Option<Point>,
    pub tag: Option<Rect>,
}

pub(super) const HELP: f32 = 17.0;

pub(super) fn label(setting: &Setting, control: Rect) -> Label {
    const GAP: f32 = 10.0;
    let tag_width = setting.tag.as_ref().map(|s| (measure(&s.text, TAG) + 16.0).min(170.0));
    let help_width = if setting.help { GAP + HELP } else { 0.0 };
    let dot_width = if setting.changed { GAP + 2.0 * DOT_RADIUS } else { 0.0 };
    let extra = tag_width.map_or(0.0, |w| w + GAP) + help_width + dot_width;
    let text = fit(&setting.label, LABEL, control.x - LABEL_X - 14.0 - extra);
    let mut x = LABEL_X + measure(&text, LABEL);
    let y = control.center().y;
    let help = setting.help.then(|| Rect::new(x + GAP, y - HELP / 2.0, HELP, HELP));
    x += help_width;
    let dot = setting.changed.then(|| Point::new(x + GAP + DOT_RADIUS, y));
    x += dot_width;
    let tag = tag_width.map(|w| Rect::new(x + GAP, y - 10.0, w, 20.0));
    Label { text, help, dot, tag }
}

pub(super) const DOT_RADIUS: f32 = 3.5;

pub(super) fn rule(x: f32, y: f32, right: f32) -> Rect {
    Rect::new(x, y, right - x, 1.0)
}

pub(super) fn highlight(rect: Rect) -> Rect {
    Rect::new(rect.x - 3.0, rect.y - 3.0, rect.width + 6.0, rect.height + 6.0)
}

/// "2 changes wait for a restart".
pub(super) fn waiting_text(count: usize) -> String {
    if count == 1 { "1 change waits for a restart".into() } else { format!("{count} changes wait for a restart") }
}

/// Where that stands, and Restart now after it.
pub(super) const WAITING_X: f32 = EDGE + 18.0;

pub(super) fn restart(view: &SettingsView) -> Option<Rect> {
    (view.waiting > 0).then(|| {
        let x = WAITING_X + measure(&waiting_text(view.waiting), FOOTER) + 14.0;
        Rect::new(x, FOOT.center().y - 15.0, measure(RESTART, VALUE) + 28.0, 30.0)
    })
}

pub(super) const TIP_WIDTH: f32 = 362.0;
pub(super) const TIP_FACT: f32 = 23.0;

/// The open tooltip: beside its row's "?", below it where there is room.
pub(super) struct Bubble {
    pub rect: Rect,
    /// The tip of its arrow.
    pub at: Point,
    pub below: bool,
    pub lines: Vec<String>,
}

impl Bubble {
    pub fn new(view: &SettingsView) -> Option<Self> {
        const AWAY: f32 = 20.0;
        let tip = view.tip.as_ref()?;
        let list = List::new(view);
        let (_, row, _) = list.visible_rows().find(|(i, _, _)| *i == tip.row)?;
        let Row::Setting(setting) = &view.rows[tip.row] else { return None };
        let middle = row.center().y;
        // Not over a row that is scrolled half away.
        if !list_rect(view).contains(Point::new(LABEL_X, middle)) {
            return None;
        }
        let mark = label(setting, control_rect(&setting.control, middle)).help?;
        let lines = wrap(&tip.text, BODY, TIP_WIDTH - 32.0, 10);
        let facts = if tip.facts.is_empty() { 0.0 } else { 14.0 + tip.facts.len() as f32 * TIP_FACT };
        let height = 28.0 + lines.len() as f32 * NOTE_HEIGHT + facts;
        let below = middle + AWAY + height <= FOOT.y - 6.0;
        let y = if below { middle + AWAY } else { middle - AWAY - height };
        let at = mark.center();
        let rect = Rect::new((at.x - 34.0).min(SIZE.width - TIP_WIDTH - EDGE), y, TIP_WIDTH, height);
        Some(Self { rect, at, below, lines })
    }
}

pub(super) fn target(view: &SettingsView, at: Point) -> Option<Target> {
    if CLOSE.contains(at) {
        return Some(Target::Close);
    }
    if Bubble::new(view).is_some_and(|b| b.rect.contains(at)) {
        // What it covers is not under the pointer.
        return None;
    }
    if at.x < SIDEBAR.right() && at.y < FOOT.y {
        return tabs(view).find(|(_, rect)| rect.contains(at)).map(|(i, _)| Target::Tab(i));
    }
    if at.y >= FOOT.y {
        return restart(view).filter(|r| r.contains(at)).map(|_| Target::Restart);
    }
    if let Some((i, _)) = inner(view).find(|(_, rect)| rect.contains(at)) {
        return Some(Target::Inner(i));
    }
    if at.x >= SIDE && view.info.reset && InfoCard::new(view).reset.is_some_and(|r| r.contains(at)) {
        return Some(Target::Reset);
    }
    let track = track(view);
    if !list_rect(view).contains(at) && !track.contains(at) {
        return None;
    }
    let list = List::new(view);
    if track.contains(at) {
        return (list.most > 0.0).then(|| Target::Scrollbar(list.scroll_at(at)));
    }
    let (i, row, _) = list.visible_rows().find(|(_, rect, _)| rect.contains(at))?;
    let Row::Setting(setting) = &view.rows[i] else { return None };
    let rect = control_rect(&setting.control, row.center().y);
    if label(setting, rect).help.is_some_and(|help| highlight(help).contains(at)) {
        return Some(Target::Help(i));
    }
    if rect.contains(at) {
        match setting.control {
            Control::Stepper { index, count, .. } => {
                let parts = widgets::stepper_parts(rect);
                if index > 0 && parts.previous.contains(at) {
                    return Some(Target::Previous(i));
                }
                if index < count.saturating_sub(1) && parts.next.contains(at) {
                    return Some(Target::Next(i));
                }
            }
            Control::Switch(_) => return Some(Target::Switch(i)),
            Control::Slider { .. } => return Some(Target::Slider(i, widgets::slider_fraction(rect, at.x))),
            Control::Key { .. } | Control::Pad { .. } | Control::Button(_) => return Some(Target::Press(i)),
            Control::Fixed(_) => {}
        }
    }
    Some(Target::Row(i))
}

pub(super) const TITLE_HEIGHT: f32 = 23.0;
pub(super) const FACT_HEIGHT: f32 = 23.0;

pub(super) struct InfoCard {
    pub rect: Rect,
    pub title: Vec<String>,
    pub notice: Vec<String>,
    pub about: Vec<String>,
    pub title_y: f32,
    pub notice_y: f32,
    pub about_y: f32,
    pub facts_y: f32,
    pub fact_count: usize,
    pub reset: Option<Rect>,
}

impl InfoCard {
    pub fn new(view: &SettingsView) -> Self {
        const BOTTOM: f32 = 15.0;
        const BEFORE_FACTS: f32 = 21.0;
        const AFTER_NOTICE: f32 = 8.0;
        const FACT_MARGINS: f32 = BEFORE_FACTS + 14.0 - (FACT_HEIGHT - NOTE_HEIGHT);
        let Info { title, notice, about, facts, reset } = &view.info;
        let y = list_rect(view).y + 4.0;
        let title = wrap(title, TITLE, INNER, 2);
        let title_y = y + 14.0;
        let notice_y = title_y + title.len() as f32 * TITLE_HEIGHT + 5.0;
        let reset_height = if *reset { BUTTON_HEIGHT } else { 0.0 };
        let available = FOOT.y - 16.0 - BOTTOM - reset_height - notice_y;
        // Reserve space for the facts and reset before wrapping the description.
        let fact_count = facts.len().min(((available - FACT_MARGINS - NOTE_HEIGHT) / FACT_HEIGHT) as usize);
        let facts_height = if fact_count > 0 { FACT_MARGINS + fact_count as f32 * FACT_HEIGHT } else { 0.0 };
        let lines = ((available - facts_height) / NOTE_HEIGHT) as usize;
        let notice = wrap(notice.as_deref().unwrap_or_default(), BODY, INNER, lines);
        let (about_y, about) = if notice.is_empty() {
            (notice_y, wrap(about, BODY, INNER, lines.min(8)))
        } else {
            // The notice matters more. Keep the description only where all of it fits.
            let end = notice_y + notice.len() as f32 * NOTE_HEIGHT;
            let lines = ((available - facts_height - (end - notice_y) - AFTER_NOTICE) / NOTE_HEIGHT).max(0.0) as usize;
            let whole = wrap(about, BODY, INNER, lines + 1);
            if whole.is_empty() || whole.len() > lines { (end, Vec::new()) } else { (end + AFTER_NOTICE, whole) }
        };
        let end = about_y + about.len() as f32 * NOTE_HEIGHT;
        let facts_y = end + BEFORE_FACTS;
        let reset = reset.then(|| Rect::new(SIDE + INSET, end + facts_height, INNER, BUTTON_HEIGHT));
        let rect = Rect::new(SIDE, y, CARD_WIDTH, end + facts_height + reset_height + BOTTOM - y);
        Self { rect, title, notice, about, title_y, notice_y, about_y, facts_y, fact_count, reset }
    }
}
