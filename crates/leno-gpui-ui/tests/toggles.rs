#![cfg(test)]

use std::time::Duration;

use gpui::{
    Background, Bounds, Context, KeyUpEvent, Keystroke, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Controls, SegmentedControl, Theme, ToggleGroup, theme,
    toggle::{Input, Model},
};

const WIDTH: f32 = 306.;

struct Page {
    style: Theme,
    muted: bool,
    formats: Model,
    range: String,
    presses: Vec<String>,
    disabled: bool,
    rtl: bool,
}

impl Page {
    fn new(formats: Model) -> Self {
        Self {
            style: theme(false),
            muted: false,
            formats,
            range: "week".into(),
            presses: Vec::new(),
            disabled: false,
            rtl: false,
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mute = Controls::new(self.style)
            .disabled(self.disabled)
            .toggle_with_icon(
                "mute",
                "Mute",
                self.muted,
                div().debug_selector(|| "icon".into()).size_full(),
                cx.listener(|this, on: &bool, _, cx| {
                    this.muted = *on;
                    this.presses.push("mute".into());
                    cx.notify();
                }),
            )
            .debug_selector(|| "mute".into());
        let formats = ToggleGroup::new(self.style, "formats", "Text format")
            .item("bold", "Bold")
            .item_enabled("italic", "Italic", false)
            .item("underline", "Underline")
            .disabled(self.disabled)
            .rtl(self.rtl)
            .build(
                &self.formats,
                cx.listener(|this, key: &str, _, cx| {
                    this.formats.on(Input::Press(key.to_owned()));
                    this.presses.push(key.to_owned());
                    cx.notify();
                }),
            )
            .debug_selector(|| "formats".into());
        let range = SegmentedControl::new(self.style, "range", "Range")
            .option("day", "Day")
            .option("week", "Week")
            .option_enabled("month", "Month", false)
            .disabled(self.disabled)
            .rtl(self.rtl)
            .build(
                &self.range,
                cx.listener(|this, key: &str, _, cx| {
                    key.clone_into(&mut this.range);
                    this.presses.push(key.to_owned());
                    cx.notify();
                }),
            )
            .debug_selector(|| "range".into());
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .child(mute)
            .child(formats)
            .child(div().w(px(WIDTH)).child(range))
    }
}

struct App<'a> {
    view: gpui::Entity<Page>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, page: Page) -> Self {
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            page
        });
        cx.simulate_resize(size(px(480.), px(320.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Page)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn click(&mut self, at: gpui::Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::default());
    }

    fn press(&mut self, key: &str) {
        self.cx.simulate_keystrokes(key);
        let keystroke = Keystroke {
            key: key.into(),
            ..Keystroke::default()
        };
        self.cx.simulate_event(KeyUpEvent { keystroke });
    }

    fn next(&mut self) {
        self.cx.update(Window::focus_next);
        self.cx.run_until_parked();
    }

    fn presses(&self) -> Vec<String> {
        self.view.read_with(self.cx, |this, _| this.presses.clone())
    }

    fn pressed(&self) -> Vec<String> {
        self.view
            .read_with(self.cx, |this, _| this.formats.value().to_vec())
    }

    fn painted(&mut self, color: gpui::Hsla) -> Option<Bounds<f32>> {
        self.cx.update(|window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.background == Background::from(color))
                .map(|quad| quad.bounds.map(|side| side.0 / scale))
        })
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }
}

#[gpui::test]
fn a_toggle_flips_from_the_pointer_and_both_keys_and_fills_when_on(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Page::new(Model::multiple(Vec::new())));
    let pressed = theme(false).pressed;
    assert!(app.painted(pressed).is_none());
    let (mute, icon) = (app.rect("mute"), app.rect("icon"));
    assert_eq!(mute.size.height, px(theme(false).control().height));
    assert!(icon.right() < mute.center().x);
    app.click(mute.center());
    assert!(app.painted(pressed).is_some());
    app.press("enter");
    app.press("space");
    assert_eq!(app.presses().len(), 3);
    app.view.read_with(app.cx, |this, _| assert!(this.muted));

    app.set(|this| this.disabled = true);
    app.click(mute.center());
    app.press("enter");
    assert_eq!(app.presses().len(), 3);
}

#[gpui::test]
fn a_group_takes_one_tab_stop_and_arrows_move_without_pressing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Page::new(Model::multiple(vec!["bold".into()])));
    app.next();
    app.next();
    // The arrow passes over the disabled item.
    app.cx.simulate_keystrokes("right");
    assert_eq!(app.presses().len(), 0);
    app.press("space");
    assert_eq!(app.pressed(), ["bold", "underline"]);
    app.press("enter");
    assert_eq!(app.pressed(), ["bold"]);
    // Leaving and coming back returns to the item used last.
    app.next();
    app.cx.update(Window::focus_prev);
    app.cx.run_until_parked();
    app.press("enter");
    assert_eq!(app.pressed(), ["bold", "underline"]);
}

#[gpui::test]
fn a_single_group_releases_the_other_and_can_be_empty(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Page::new(Model::single(None)));
    let row = app.rect("formats");
    let y = row.center().y;
    let (first, last) = (
        point(row.left() + px(12.), y),
        point(row.right() - px(12.), y),
    );
    app.click(first);
    assert_eq!(app.pressed(), ["bold"]);
    app.click(last);
    assert_eq!(app.pressed(), ["underline"]);
    app.click(last);
    assert_eq!(app.pressed().len(), 0);
    app.click(row.center());
    assert_eq!(app.pressed().len(), 0);
    app.set(|this| this.rtl = true);
    app.click(first);
    assert_eq!(app.pressed(), ["underline"]);
}

#[gpui::test]
fn segments_share_the_width_and_the_pill_glides_to_the_choice(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Page::new(Model::single(None)));
    let pill = theme(false).key_surface;
    let range = app.rect("range");
    assert_eq!(range.size.width, px(WIDTH));
    let start = app.painted(pill).unwrap_or_default();
    assert!((start.center().x - WIDTH / 2.).abs() < 1., "{start:?}");
    assert!((start.size.width - WIDTH / 3.).abs() < 4., "{start:?}");

    app.click(point(px(40.), range.center().y));
    assert_eq!(app.presses(), ["day"]);
    let advance = |app: &mut App, millis| {
        app.cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        app.cx.update(Window::simulate_next_frame);
        app.cx.run_until_parked();
        app.painted(pill).unwrap_or_default()
    };
    advance(&mut app, 0);
    let moving = advance(&mut app, 50);
    let end = advance(&mut app, 900);
    assert!(end.origin.x < moving.origin.x && moving.origin.x < start.origin.x);
    assert!((end.center().x - WIDTH / 6.).abs() < 2., "{end:?}");

    app.click(point(px(WIDTH - 40.), range.center().y));
    app.set(|this| this.disabled = true);
    app.click(range.center());
    assert_eq!(app.presses(), ["day"]);
}

#[gpui::test]
fn arrows_choose_a_segment_and_follow_the_reading_direction(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Page::new(Model::single(None)));
    app.set(|this| this.rtl = true);
    for _ in 0..3 {
        app.next();
    }
    let chosen = |app: &App| app.view.read_with(app.cx, |this, _| this.range.clone());
    app.cx.simulate_keystrokes("right");
    assert_eq!(chosen(&app), "day");
    app.cx.simulate_keystrokes("left");
    assert_eq!(chosen(&app), "week");
}

#[gpui::test]
fn the_roles_and_states_reach_assistive_technology(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Page::new(Model::multiple(vec!["bold".into()])));
    let tree = app.heard();
    let node = |role: &str, label: &str| {
        let label = format!(r#""label":"{label}""#);
        let role = format!(r#""role":"{role}""#);
        let nodes = tree.split(r#""aria":{"#).skip(1);
        let mut found = nodes.filter(|n| n.starts_with(&role) && n.contains(&label));
        let node = found.next().unwrap_or_default().to_owned();
        assert!(
            !node.is_empty() && found.next().is_none(),
            "{role} {label} {tree}"
        );
        node
    };
    assert!(node("Button", "Mute").contains(r#""toggled":"False""#));
    assert!(node("Button", "Bold").contains(r#""toggled":"True""#));
    node("Group", "Textformat");
    node("RadioGroup", "Range");
    assert!(node("RadioButton", "Week").contains(r#""toggled":"True""#));
    assert!(node("RadioButton", "Day").contains(r#""toggled":"False""#));
}
