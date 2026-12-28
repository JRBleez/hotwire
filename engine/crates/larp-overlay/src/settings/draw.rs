use super::layout::*;
use super::{Control, Row, Setting, SettingsView, Target, SIZE};
use crate::text::{baseline, fit, measure, Face, TextStyle};
use crate::widgets::{self, ButtonLook, Stepper};
use crate::{Canvas, Limiter, Picture, Point, Rect, Rgb, Size, Theme};

const RADIUS: f32 = 14.0;
/// The wanted lights at the launcher's edges, softer over the game.
const RED: Rgb = Rgb::hex(0xff3040);
const BLUE: Rgb = Rgb::hex(0x2f6bff);
const LIGHTS: f32 = 0.2;

pub(super) fn panel(view: &SettingsView, theme: &Theme, scale: f32, opacity: u32) -> Picture {
    let mut canvas = Canvas::panel(SIZE, scale, theme.bg, opacity);
    let reach = Size::new(300.0, 460.0);
    canvas.glow(Point::new(0.0, SIZE.height * 0.42), reach, RED, LIGHTS);
    canvas.glow(Point::new(SIZE.width, SIZE.height * 0.42), reach, BLUE, LIGHTS);
    sidebar(&mut canvas, theme, view);
    header(&mut canvas, theme, view);
    list(&mut canvas, theme, view);
    if view.info != Default::default() {
        info(&mut canvas, theme, view);
    }
    footer(&mut canvas, theme, view);
    tip(&mut canvas, theme, view);
    canvas.outline(PANEL, RADIUS, 1.0, theme.line_strong);
    canvas.finish(RADIUS)
}

fn text(c: &mut Canvas, x: f32, y: f32, s: &str, style: TextStyle, colour: Rgb) -> f32 {
    c.text(Point::new(x, baseline(y, style)), s, style, colour)
}

fn centred(c: &mut Canvas, rect: Rect, s: &str, style: TextStyle, colour: Rgb) {
    let s = fit(s, style, rect.width);
    text(c, rect.center().x - measure(&s, style) / 2.0, rect.center().y, &s, style, colour);
}

fn right(c: &mut Canvas, x: f32, y: f32, s: &str, style: TextStyle, colour: Rgb) {
    text(c, x - measure(s, style), y, s, style, colour);
}

fn sidebar(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    widgets::logo(c, Point::new(LOGO.x, LOGO.y), LOGO.width);
    widgets::wordmark(c, t, Point::new(LOGO.right() + 10.0, LOGO.y + 6.0), 19.5);
    c.fill(Rect::new(SIDEBAR.right() - 1.0, 0.0, 1.0, SIDEBAR.height), t.line);
    for (i, rect) in tabs(view) {
        let open = i == view.tab;
        let y = rect.center().y;
        if open {
            c.surface(rect, 9.0, t.surface);
            c.rounded(Rect::new(0.0, y - 10.0, 4.0, 20.0), 2.0, t.accent);
        }
        let ink = if open || view.hover == Some(Target::Tab(i)) { t.fg } else { t.muted };
        icon(c, &view.tabs[i], Point::new(rect.x + 22.0, y), if open { t.accent } else { ink });
        text(c, rect.x + 44.0, y, &fit(&view.tabs[i], NAV, rect.width - 52.0), NAV, ink);
    }
    stats(c, t, view);
}

/// The frame rate, the card's memory and what holds the game back, on every page.
fn stats(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    if view.fps.is_none() && view.vram.is_none() && view.limiter.is_none() {
        return;
    }
    card(c, t, STATS);
    let small = TextStyle::new(Face::Regular, 13.0);
    let bold = TextStyle::new(Face::SemiBold, 13.0);
    let (x, end) = (STATS.x + 14.0, STATS.right() - 14.0);
    if let Some(fps) = view.fps.filter(|v| v.is_finite() && *v >= 0.0) {
        let y = STATS.y + 26.0;
        let width = text(c, x, y, &format!("{fps:.0}"), TextStyle::new(Face::ItalicBlack, 30.0), t.fg);
        text(c, x + width + 6.0, y + 5.0, "FPS", TextStyle::new(Face::ItalicBold, 13.0), t.muted);
        if fps >= 1.0 {
            right(c, end, y + 5.0, &format!("{:.1} ms", 1000.0 / fps), small, t.muted);
        }
    }
    if let Some(memory) = &view.vram {
        let gb = |bytes: u64| bytes as f64 / 1_073_741_824.0;
        let y = STATS.y + 62.0;
        text(c, x, y, "VRAM", small, t.muted);
        // What it has to stay under: the layer's target, else what Windows gives.
        let limit = memory.target.filter(|&n| n > 0).unwrap_or(memory.budget);
        let used = if limit > 0 {
            format!("{:.1} / {:.1} GB", gb(memory.used), gb(limit))
        } else {
            format!("{:.1} GB", gb(memory.used))
        };
        right(c, end, y, &used, bold, t.fg);
        let fraction = if limit > 0 { (memory.used as f32 / limit as f32).min(1.0) } else { 0.0 };
        widgets::meter(c, t, Rect::new(x, y + 13.0, end - x, 5.0), fraction, true);
    }
    if let Some(Limiter { headline, figure, urgent, .. }) = &view.limiter {
        let y = STATS.y + 104.0;
        text(c, x, y, &fit(headline, bold, end - x), bold, if *urgent { t.warn } else { t.fg });
        text(c, x, y + 19.0, &fit(figure.as_deref().unwrap_or("Holding your FPS back"), small, end - x), small, t.muted);
    }
}

fn header(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let width = CLOSE.x - LABEL_X - 20.0;
    if let Some(name) = view.tabs.get(view.tab) {
        text(c, LABEL_X, 34.0, &fit(name, PAGE, width), PAGE, t.fg);
    }
    text(c, LABEL_X, 62.0, &fit(&view.lead, NOTE, SIZE.width - EDGE - LABEL_X), NOTE, t.muted);
    if let Some(bar) = inner_bar(view) {
        c.surface(bar, 10.0, t.panel);
        c.outline(bar, 10.0, 1.0, t.line);
    }
    for (i, rect) in inner(view) {
        let ink = if i == view.inner_tab {
            c.rounded(rect, 7.0, t.accent);
            t.on_accent
        } else if view.hover == Some(Target::Inner(i)) {
            t.fg
        } else {
            t.muted
        };
        centred(c, rect, &view.inner[i], INNER_TAB, ink);
    }
    let hover = view.hover == Some(Target::Close);
    if hover {
        c.rounded(CLOSE, 7.0, t.surface);
    }
    let y = CLOSE.center().y;
    let key = if view.close.is_empty() { "Esc" } else { &view.close };
    let x = CLOSE.right() - 10.0 - widgets::key_cap_width(key);
    widgets::key_cap(c, t, Point::new(x, y), key);
    right(c, x - 8.0, y, "Close", FOOTER, if hover { t.fg } else { t.muted });
}

fn list(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let list = List::new(view);
    let area = list_rect(view);
    c.clipped(area, |c| {
        for (i, rect, line) in list.visible_rows() {
            match &view.rows[i] {
                Row::Heading { title, major, .. } => {
                    let end = rect.right() - (LABEL_X - rect.x);
                    if *major {
                        c.fill(rule(LABEL_X, rect.y, end), t.line);
                    }
                    let y = rect.y + line.title_middle;
                    if *major {
                        text(c, LABEL_X, y, &fit(title, TITLE, end - LABEL_X), TITLE, t.fg);
                    } else {
                        text(c, LABEL_X, y, &fit(&title.to_uppercase(), GROUP, end - LABEL_X), GROUP, t.muted);
                    }
                    let mut y = rect.y + line.note_top;
                    for note in &line.notes {
                        text(c, LABEL_X, y + NOTE_HEIGHT / 2.0, note, NOTE, t.muted);
                        y += NOTE_HEIGHT;
                    }
                }
                Row::Setting(setting) => row(c, t, view, i, rect, setting),
            }
        }
    });
    if let Some(thumb) = list.thumb() {
        let hover = matches!(view.hover, Some(Target::Scrollbar(_)));
        c.rounded(thumb, 2.0, if hover { t.muted } else { t.line_strong });
    }
}

fn row(c: &mut Canvas, t: &Theme, view: &SettingsView, i: usize, rect: Rect, setting: &Setting) {
    let selected = view.selected == i;
    if selected {
        c.surface(rect.inset(1.0), 9.0, t.surface);
        c.outline(rect.inset(1.0), 9.0, 1.5, t.accent);
    }
    let y = rect.center().y;
    let control = control_rect(&setting.control, y);
    let label = label(setting, control);
    text(c, LABEL_X, y, &label.text, LABEL, t.fg);
    if let Some(mark) = label.help {
        let open = view.tip.as_ref().is_some_and(|tip| tip.row == i);
        let ink = if open {
            c.rounded(mark, HELP / 2.0, t.accent);
            t.on_accent
        } else {
            c.outline(mark, HELP / 2.0, 1.2, t.line_strong);
            if view.hover == Some(Target::Help(i)) { t.fg } else { t.muted }
        };
        centred(c, mark, "?", TextStyle::new(Face::Bold, 11.5), ink);
    }
    if let (Some(tag), Some(bounds)) = (&setting.tag, label.tag) {
        let (line, ink) = if tag.warn { (t.warn, t.warn) } else { (t.line_strong, t.muted) };
        c.outline(bounds, 10.0, 1.0, line);
        centred(c, Rect::new(bounds.x + 7.0, bounds.y, bounds.width - 14.0, bounds.height), &tag.text, TAG, ink);
    }
    if let Some(dot) = label.dot {
        c.circle(dot, DOT_RADIUS, t.accent);
    }

    let hover = view.hover;
    let pressed = hover == Some(Target::Press(i));
    match &setting.control {
        Control::Stepper { value, index, count } => {
            let hover = match hover {
                Some(Target::Previous(n)) if n == i => -1,
                Some(Target::Next(n)) if n == i => 1,
                _ => 0,
            };
            let stepper = Stepper {
                value, pips: (*index, *count), previous: *index > 0, next: *index < count.saturating_sub(1),
                hover, selected,
            };
            widgets::stepper(c, t, control, &stepper);
        }
        Control::Switch(on) => {
            if hover == Some(Target::Switch(i)) {
                c.rounded(highlight(control), 16.0, t.hover);
            }
            widgets::switch(c, t, control, *on);
        }
        Control::Slider { value, fraction } => {
            if matches!(hover, Some(Target::Slider(n, _)) if n == i) {
                c.rounded(highlight(control), 7.0, t.hover);
            }
            widgets::slider(c, t, control, *fraction);
            let bounds = slider_value(control);
            let s = fit(value, VALUE, bounds.width);
            text(c, bounds.right() - measure(&s, VALUE), y, &s, VALUE, t.fg);
        }
        Control::Key { text, listening } => {
            let look = if *listening { ButtonLook::Listening } else { ButtonLook::Key };
            widgets::button(c, t, control, text, look, pressed, selected);
        }
        Control::Pad { buttons, look, listening } => {
            let text = pad_text(buttons, *listening);
            let look_of = if *listening { ButtonLook::Listening } else { ButtonLook::Key };
            widgets::button(c, t, control, text, look_of, pressed, selected);
            if text.is_empty() {
                let wide = crate::pad::row_width(buttons, *look, PAD_ICON, PAD_GAP);
                let x = control.center().x - wide / 2.0;
                crate::pad::draw_row(c, x, control.center().y, PAD_ICON, PAD_GAP, buttons, *look);
            }
        }
        Control::Button(text) => widgets::button(c, t, control, text, ButtonLook::Key, pressed, selected),
        Control::Fixed(value) => right(c, control.right() - 8.0, y, &fit(value, VALUE, control.width - 8.0), VALUE, t.muted),
    }
}

fn card(c: &mut Canvas, t: &Theme, rect: Rect) {
    c.surface(rect, 12.0, t.panel);
    c.outline(rect, 12.0, 1.0, t.line);
}

fn info(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let layout = InfoCard::new(view);
    card(c, t, layout.rect);
    let x = layout.rect.x + INSET;
    let mut y = layout.title_y + TITLE_HEIGHT / 2.0;
    for title in &layout.title {
        text(c, x, y, title, TITLE, t.fg);
        y += TITLE_HEIGHT;
    }
    y = layout.notice_y + NOTE_HEIGHT / 2.0;
    for line in &layout.notice {
        text(c, x, y, line, BODY, t.warn);
        y += NOTE_HEIGHT;
    }
    y = layout.about_y + NOTE_HEIGHT / 2.0;
    for line in &layout.about {
        text(c, x, y, line, BODY, t.muted);
        y += NOTE_HEIGHT;
    }
    if layout.fact_count > 0 {
        c.fill(rule(x, layout.facts_y - 9.0, x + INNER), t.line);
    }
    y = layout.facts_y + NOTE_HEIGHT / 2.0;
    for (label, value) in view.info.facts.iter().take(layout.fact_count) {
        let label = fit(label, BODY, INNER / 2.0);
        let width = text(c, x, y, &label, BODY, t.muted);
        let style = TextStyle::new(Face::SemiBold, BODY.size);
        let value = fit(value, style, INNER - width - 14.0);
        text(c, x + INNER - measure(&value, style), y, &value, style, t.fg);
        y += FACT_HEIGHT;
    }
    if let Some(rect) = layout.reset {
        widgets::button(c, t, rect, RESET, ButtonLook::Key, view.hover == Some(Target::Reset), false);
    }
}

fn footer(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    c.surface(FOOT, 0.0, t.panel);
    c.fill(rule(FOOT.x, FOOT.y, FOOT.right()), t.line);
    let y = FOOT.center().y;
    let mut left = EDGE;
    if let Some(button) = restart(view) {
        c.circle(Point::new(EDGE + 6.0, y), 4.0, t.warn);
        text(c, WAITING_X, y, &waiting_text(view.waiting), FOOTER, t.fg);
        widgets::button(c, t, button, RESTART, ButtonLook::Key, view.hover == Some(Target::Restart), false);
        left = button.right() + 18.0;
    } else if view.status.is_none() {
        let version = fit(&format!("Hotwire {}", view.version), FOOTER, 240.0);
        left += text(c, EDGE, y, &version, FOOTER, t.muted) + 22.0;
    }
    // What just happened comes before the hints that no longer fit.
    let status = view.status.as_ref().map(|s| (fit(&s.text, FOOTER, FOOT.right() - EDGE - left), s.problem));
    let hints_from = left + status.as_ref().map_or(0.0, |(s, _)| measure(s, FOOTER) + 22.0);
    let mut x = FOOT.right() - EDGE;
    for hint in view.hints.iter().rev() {
        let start = x - widgets::key_hint_width(hint);
        if start < hints_from {
            break;
        }
        widgets::key_hint(c, t, Point::new(start, y), hint);
        x = start - 16.0;
    }
    if let Some((s, problem)) = status {
        text(c, left, y, &s, FOOTER, if problem { t.danger } else { t.fg });
    }
}

/// The bubble a "?" opens, over everything else.
fn tip(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let (Some(bubble), Some(tip)) = (Bubble::new(view), &view.tip) else { return };
    let r = bubble.rect;
    let fill = t.surface.mix(t.hover, 0.5);
    c.rounded(r, 11.0, fill);
    c.outline(r, 11.0, 1.2, t.accent);
    // Its arrow: the edge's colour, then the inside over the edge.
    let (edge, way) = if bubble.below { (r.y, -1.0) } else { (r.bottom(), 1.0) };
    let mut arrow = |half: f32, from: f32, colour: Rgb| {
        let x = bubble.at.x;
        let points = [Point::new(x - half, from), Point::new(x, from + 9.0 * way), Point::new(x + half, from)];
        c.polygon(&points, colour);
    };
    arrow(9.0, edge, t.accent);
    arrow(8.5, edge - 2.0 * way, fill);
    let (x, end) = (r.x + 16.0, r.right() - 16.0);
    let mut y = r.y + 24.0;
    for line in &bubble.lines {
        text(c, x, y, line, BODY, t.fg);
        y += NOTE_HEIGHT;
    }
    if !tip.facts.is_empty() {
        c.fill(rule(x, y - 3.0, end), t.line_strong);
        y += 15.0;
        let style = TextStyle::new(Face::SemiBold, NOTE.size);
        for (label, value) in &tip.facts {
            let width = text(c, x, y, label, NOTE, t.muted);
            right(c, end, y, &fit(value, style, end - x - width - 14.0), style, t.fg);
            y += TIP_FACT;
        }
    }
}

/// Small line pictures, as the launcher's sidebar has.
fn icon(c: &mut Canvas, name: &str, at: Point, k: Rgb) {
    let p = |x: f32, y: f32| Point::new(at.x + x, at.y + y);
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::new(at.x + x, at.y + y, w, h);
    let w = 1.6;
    match name {
        "Graphics" => {
            c.outline(r(-8.5, -7.0, 17.0, 14.0), 3.0, w, k);
            c.line(&[p(-6.0, 4.0), p(-2.0, -0.5), p(1.0, 2.5), p(3.5, 0.0), p(6.5, 4.0)], w, k);
            c.circle(p(3.5, -3.2), 1.6, k);
        }
        "Display" => {
            c.outline(r(-9.0, -7.5, 18.0, 12.0), 2.5, w, k);
            c.line(&[p(-4.0, 8.0), p(4.0, 8.0)], w, k);
            c.line(&[p(0.0, 4.5), p(0.0, 8.0)], w, k);
        }
        "Controls" => {
            c.outline(r(-5.5, -8.5, 11.0, 17.0), 5.5, w, k);
            c.line(&[p(0.0, -5.0), p(0.0, -1.5)], w, k);
        }
        "Controller" | "DualSense" => {
            c.outline(r(-9.5, -5.5, 19.0, 11.5), 5.5, w, k);
            c.line(&[p(-6.5, 0.0), p(-2.5, 0.0)], w, k);
            c.line(&[p(-4.5, -2.0), p(-4.5, 2.0)], w, k);
            if name == "Controller" {
                c.circle(p(3.2, 1.2), 1.4, k);
                c.circle(p(6.0, -1.2), 1.4, k);
            } else {
                c.outline(r(-1.5, -3.0, 3.0, 3.0), 1.0, 1.0, k);
                c.line(&[p(3.6, 1.5), p(5.2, -1.6), p(6.8, 1.5), p(3.6, 1.5)], 1.2, k);
            }
        }
        "Advanced" => for (y, x) in [(-5.5, 3.0), (0.0, -3.5), (5.5, 1.5)] {
            c.line(&[p(-8.5, y), p(8.5, y)], w, k);
            c.circle(p(x, y), 2.8, k);
        },
        "Game" => c.polygon(&[p(-5.5, -8.0), p(8.0, 0.0), p(-5.5, 8.0)], k),
        _ => {
            c.line(&[p(0.0, -8.5), p(0.0, -1.0)], w, k);
            let arc: Vec<Point> = (0..=20).map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + 0.65 + (i as f32 / 20.0) * (std::f32::consts::TAU - 1.3);
                p(7.0 * a.cos(), 0.8 + 7.0 * a.sin())
            }).collect();
            c.line(&arc, w, k);
        }
    }
}
