use super::layout::*;
use super::*;
use crate::{text::{fit, measure}, widgets, Rect};

fn setting(label: &str, control: Control) -> Row {
    Row::Setting(Setting { label: label.into(), control, changed: false, tag: None, help: false })
}

fn page() -> SettingsView {
    let mut rows = vec![
        Row::Heading { title: "Image quality".into(), note: None, major: false },
        setting("Upscaling", Control::Stepper { value: "DLSS".into(), index: 1, count: 4 }),
        setting("HDR", Control::Switch(true)),
        setting("Peak brightness", Control::Slider { value: "1000 nits".into(), fraction: 0.5 }),
        setting("Special ability", Control::Key { text: "CapsLock, Mouse4".into(), listening: false }),
        setting("Reset mouse and keyboard", Control::Button("Reset".into())),
        setting("Resolution", Control::Fixed("1920×1080".into())),
    ];
    rows.extend(vec![setting("Shadows", Control::Switch(false)); 10]);
    rows.push(Row::Heading {
        title: "Engine overrides".into(),
        note: Some("Some settings can break the picture. ".repeat(3)),
        major: true,
    });
    rows.extend(vec![setting("Sun shadows", Control::Switch(true)); 12]);
    SettingsView {
        version: "0.7.8".into(),
        tabs: ["Game", "Graphics", "Display", "Controls", "Advanced"].map(String::from).into(),
        tab: 1,
        vram: Some(Vram::default()),
        rows,
        selected: 1,
        scroll: 0.0,
        info: Info {
            title: "Neural Rendering resolution".into(),
            notice: None,
            about: "A long description of how the picture changes. ".repeat(12),
            facts: vec![("Applies".into(), "Next start".into()), ("Default".into(), "On".into())],
            reset: true,
        },
        ..Default::default()
    }
}

fn control(view: &SettingsView, index: usize) -> Rect {
    let list = List::new(view);
    let (_, row, _) = list.visible_rows().find(|(i, _, _)| *i == index).unwrap();
    let Row::Setting(setting) = &view.rows[index] else { panic!("expected setting") };
    control_rect(&setting.control, row.center().y)
}

/// Every page's name is whole in the sidebar, above the live numbers, and the tabs inside a page
/// are whole left of the card.
#[test]
fn every_page_and_tab_is_whole() {
    let mut view = page();
    let mut top = LOGO.bottom();
    for (i, rect) in tabs(&view) {
        let room = rect.width - 52.0;
        assert_eq!(fit(&view.tabs[i], NAV, room), view.tabs[i]);
        assert!(rect.y >= top && rect.bottom() < STATS.y && rect.right() < SIDEBAR.right());
        assert_eq!(view.target(rect.center()), Some(Target::Tab(i)));
        top = rect.bottom();
    }
    assert!(inner_bar(&view).is_none());
    let plain = list_rect(&view);
    view.inner = ["Mouse and keyboard", "Controller", "DualSense"].map(String::from).into();
    let bar = inner_bar(&view).unwrap();
    assert!(list_rect(&view).y > bar.bottom() && list_rect(&view).y > plain.y);
    for (i, rect) in inner(&view) {
        assert!(rect.width >= measure(&view.inner[i], INNER_TAB) + 20.0);
        assert!(bar.contains(rect.center()) && rect.right() <= list_rect(&view).right());
        assert_eq!(view.target(rect.center()), Some(Target::Inner(i)));
    }
}

/// A "?" is its own target, its bubble stays in the panel wherever the row is, and what the
/// bubble covers can't be pressed through it.
#[test]
fn a_tooltip_stands_by_its_row_and_covers_what_is_under_it() {
    let mut view = page();
    for row in &mut view.rows {
        if let Row::Setting(s) = row { s.help = true }
    }
    let text = "What the setting does, in plain words, for someone who has not met it before. ".repeat(3);
    for row in 0..view.rows.len() {
        let Row::Setting(s) = &view.rows[row] else { continue };
        let s = s.clone();
        view.tip = None;
        view.scroll = view.scroll_to(row);
        let bounds = control(&view, row);
        let mark = label(&s, bounds).help.unwrap();
        assert_eq!(view.target(mark.center()), Some(Target::Help(row)));
        assert!(mark.right() < bounds.x);
        view.tip = Some(Tip { row, text: text.clone(), facts: vec![("Needs".into(), "An RTX card".into())] });
        let bubble = Bubble::new(&view).unwrap();
        assert!(bubble.rect.y > 0.0 && bubble.rect.bottom() < FOOT.y && bubble.rect.right() < SIZE.width);
        assert_eq!(bubble.lines.join(" "), text.trim());
        assert!(!bubble.rect.contains(mark.center()));
        assert_eq!(view.target(bubble.rect.center()), None);
        assert_eq!(view.target(mark.center()), Some(Target::Help(row)));
    }
    // Scrolled away, it is gone.
    view.tip = Some(Tip { row: 1, text, facts: vec![] });
    view.scroll = view.scroll_most();
    assert!(Bubble::new(&view).is_none());
}

#[test]
fn restart_now_is_there_only_while_changes_wait() {
    let mut view = page();
    assert!(restart(&view).is_none());
    for waiting in [1, 12] {
        view.waiting = waiting;
        let button = restart(&view).unwrap();
        assert!(FOOT.contains(button.center()) && button.right() < SIZE.width / 2.0);
        assert_eq!(view.target(button.center()), Some(Target::Restart));
    }
    assert_eq!(view.target(Point::new(SIZE.width - 30.0, FOOT.center().y)), None);
}

/// A row of controller buttons is as wide as its pictures, says so when it has
/// none or listens, and is pressed like a key.
#[test]
fn a_pad_row_shows_its_buttons_and_is_pressed_like_a_key() {
    let row = |buttons: Vec<u8>, listening: bool| Control::Pad { buttons, look: PadLook::PlayStation, listening };
    let one = control_rect(&row(vec![0], false), 100.0);
    let three = control_rect(&row(vec![0, 1, 2], false), 100.0);
    assert!(three.width >= one.width);
    assert_eq!(pad_text(&[], false), "None");
    assert_eq!(pad_text(&[3], true), "Press a button");
    assert_eq!(pad_text(&[3], false), "");
    let mut view = page();
    view.rows[1] = setting("Jump", row(vec![2], false));
    let rect = control(&view, 1);
    assert!(matches!(target(&view, rect.center()), Some(Target::Press(1))));
}

#[test]
fn pointer_hits_controls_before_their_rows() {
    let view = page();
    let list = list_rect(&view);
    let step = widgets::stepper_parts(control(&view, 1));
    let card = InfoCard::new(&view);
    assert_eq!(card.about.len(), 8);
    assert_eq!(card.fact_count, view.info.facts.len());
    assert!(card.rect.x > track(&view).right());
    assert!(card.rect.bottom() < FOOT.y);
    assert!(card.rect.contains(card.reset.unwrap().center()));
    for (bounds, expected) in [
        (CLOSE, Target::Close),
        (step.previous, Target::Previous(1)),
        (step.next, Target::Next(1)),
        (step.value, Target::Row(1)),
        (control(&view, 2), Target::Switch(2)),
        (control(&view, 3), Target::Slider(3, 0.5)),
        (control(&view, 4), Target::Press(4)),
        (control(&view, 5), Target::Press(5)),
        (control(&view, 6), Target::Row(6)),
        (card.reset.unwrap(), Target::Reset),
        (List::new(&view).thumb().unwrap(), Target::Scrollbar(0.0)),
    ] {
        assert!(bounds.height >= 24.0);
        assert_eq!(view.target(bounds.center()), Some(expected));
    }
    assert_eq!(view.target(Point::new(-1.0, list.y)), None);
    assert_eq!(view.target(Point::new(LABEL_X, list.y + 16.0)), None);
}

#[test]
fn long_values_leave_room_for_the_label_tag_and_dot() {
    let mut setting = Setting {
        label: "Texture distance, medium mat.".into(),
        control: Control::Fixed("1920×1080".into()),
        changed: true,
        tag: Some("Environment".into()),
        help: true,
    };
    let bounds = control_rect(&setting.control, 0.0);
    assert_eq!(label(&setting, bounds).text, setting.label);
    setting.label = setting.label.repeat(4);
    let shortened = label(&setting, bounds);
    assert!(shortened.text.ends_with('…'));
    assert!(shortened.help.unwrap().right() < shortened.dot.unwrap().x - DOT_RADIUS);
    assert!(shortened.dot.unwrap().x + DOT_RADIUS < shortened.tag.unwrap().x);
    assert!(shortened.tag.unwrap().right() < bounds.x);
    let mut view = page();
    let track = control(&view, 3);
    if let Row::Setting(s) = &mut view.rows[3] {
        s.control = Control::Slider { value: "400 nits".into(), fraction: 0.0 };
    }
    assert_eq!(control(&view, 3), track);
}

#[test]
fn a_notice_stays_whole_and_never_pushes_the_facts_or_reset_out() {
    let mut view = page();
    let notice = "DLSS was not loaded when the game started. On RTX 20 and 30, turn on Unlock frame generation or DLSS \
                  INT8 in the launcher, then restart the game. To use frame generation now, pick FSR.";
    view.info.title = "Frame generation type".into();
    view.info.notice = Some(notice.into());
    view.info.facts = ["Applies", "Generating now", "Ready now", "Default"].map(|f| (f.into(), "FSR".into())).into();
    for (about, shown) in [("Short.".to_owned(), true), ("A long description. ".repeat(60), false)] {
        view.info.about = about;
        let card = InfoCard::new(&view);
        assert_eq!(card.notice.join(" "), notice);
        assert_eq!(!card.about.is_empty(), shown);
        assert_eq!(card.fact_count, 4);
        let notice_end = card.notice_y + card.notice.len() as f32 * NOTE_HEIGHT;
        assert!(card.about_y >= notice_end && card.facts_y > card.about_y);
        assert!(card.rect.bottom() < FOOT.y && card.rect.contains(card.reset.unwrap().center()));
        assert_eq!(view.target(card.reset.unwrap().center()), Some(Target::Reset));
    }
    // A warning tag uses the warning colour, and only then.
    let theme = Theme::EMBER;
    view.info = Info::default();
    let inked = |view: &SettingsView| {
        let p = view.draw(&theme, 1.0);
        p.pixels.contains(&theme.warn.0)
    };
    for warn in [false, true] {
        if let Row::Setting(s) = &mut view.rows[1] {
            s.tag = Some(Tag { text: "Restart required".into(), warn });
        }
        assert_eq!(inked(&view), warn);
    }
}

#[test]
fn partial_rows_only_receive_hits_inside_the_clip() {
    let mut view = page();
    let list_area = list_rect(&view);
    let switch = control(&view, 2).center();
    view.scroll = switch.y - list_area.y;
    assert_eq!(view.target(Point::new(switch.x, list_area.y - 1.0)), None);
    assert_eq!(view.target(Point::new(switch.x, list_area.y + 1.0)), Some(Target::Switch(2)));
    let bottom = control(&view, 12).center();
    view.scroll += bottom.y - list_area.bottom();
    assert_eq!(view.target(Point::new(bottom.x, list_area.bottom() - 1.0)), Some(Target::Switch(12)));
    assert_eq!(view.target(Point::new(bottom.x, list_area.bottom())), None);
}

#[test]
fn drag_continues_outside_the_control_and_clamps_at_either_end() {
    let mut view = page();
    let track = track(&view);
    let x = control(&view, 3).center().x;
    let before = Point::new(-100.0, -100.0);
    let after = Point::new(SIZE.width + 100.0, SIZE.height + 100.0);
    view.scroll = view.scroll_most();
    assert_eq!(view.slider_fraction(3, before), 0.0);
    assert_eq!(view.slider_fraction(3, Point::new(x, after.y)), 0.5);
    assert_eq!(view.slider_fraction(3, after), 1.0);
    assert_eq!(view.scroll_at(before), 0.0);
    assert_eq!(view.scroll_at(after), view.scroll);
    view.scroll *= 0.4;
    let thumb = List::new(&view).thumb().unwrap();
    assert!((view.scroll_at(thumb.center()) - view.scroll).abs() < 0.001);
    assert!(matches!(view.target(Point::new(track.x + 0.5, thumb.y)), Some(Target::Scrollbar(_))));
}

#[test]
fn navigation_keeps_each_row_and_its_heading_visible() {
    let mut view = page();
    let list_area = list_rect(&view);
    let most = view.scroll_most();
    for start in [0.0, most * 0.5, most] {
        for i in 0..view.rows.len() {
            view.scroll = start;
            view.scroll = view.scroll_to(i);
            let list = List::new(&view);
            let (_, rect, _) = list.visible_rows().find(|(n, _, _)| *n == i).unwrap();
            assert!(rect.y >= list_area.y && rect.bottom() <= list_area.bottom());
            if i > 0 && matches!(view.rows[i - 1], Row::Heading { .. }) {
                let (_, heading, _) = list.visible_rows().find(|(n, _, _)| *n == i - 1).unwrap();
                assert!(heading.y >= list_area.y);
            }
            assert_eq!(view.scroll_to(i), view.scroll);
        }
    }
    assert_eq!(view.scroll_to(1), 0.0);
    view.scroll = 0.0;
    assert_eq!(view.scroll_to(view.rows.len() - 1), most);
}

#[test]
fn empty_page_has_no_scroll_or_row_targets() {
    let mut view = page();
    let track = track(&view);
    view.rows.clear();
    view.tabs.clear();
    view.info = Info::default();
    view.vram = None;
    view.scroll = 100.0;
    assert_eq!(view.scroll_most(), 0.0);
    assert_eq!(view.scroll_at(track.center()), 0.0);
    assert_eq!(view.scroll_to(0), 0.0);
    assert_eq!(view.slider_fraction(0, list_rect(&view).center()), 0.0);
    assert_eq!(view.target(list_rect(&view).center()), None);
    assert_eq!(view.target(track.center()), None);
    assert_eq!(view.target(LOGO.center()), None);
    let picture = view.draw(&Theme::EMBER, 1.0);
    assert_eq!(picture.width, SIZE.width as u32);
}

#[test]
fn menu_hud_and_notices_share_background_opacity() {
    use crate::{Notice, PerfView};
    let progress = Notice::Progress {
        headline: "Preparing shaders".into(), detail: None, done: Some((1, 2)), warning: None,
    };
    let perf = PerfView { fps: Some(60.0), frames_ms: vec![16.7; 120], ..Default::default() };
    for preset in ["paper", "ember"] {
        let theme = Theme::parse(preset);
        for (opacity, alpha) in [(40, 102), (80, 204), (100, 255)] {
            for p in [
                page().draw_with_opacity(&theme, 1.0, opacity),
                perf.draw_with_opacity(&theme, 1.0, opacity),
                progress.draw_with_opacity(&theme, 1.0, 520.0, opacity),
            ] {
                assert_eq!(p.alpha[0], 0);
                assert!(p.alpha.iter().filter(|&&a| a == alpha).count() > p.alpha.len() / 4);
                for ink in [theme.fg, theme.accent] {
                    assert!(p.pixels.iter().zip(&p.alpha).any(|(&rgb, &a)| a == 255 && rgb == ink.0),
                        "{preset}, {opacity}, width {}, ink {ink:?}", p.width);
                }
            }
        }
    }
}
