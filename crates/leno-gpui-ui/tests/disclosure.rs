#![cfg(test)]

use std::time::Duration;

use gpui::{
    Bounds, Context, Focusable, KeyUpEvent, Keystroke, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{
    Accordion, ButtonKind, Collapsible, Controls, Editor, Input as TextInput, Theme,
    accordion::{Input, Model},
    theme,
};

const CONTENT: f32 = 60.;
const WIDTH: f32 = 240.;

fn rect(cx: &mut VisualTestContext, key: &'static str) -> Bounds<Pixels> {
    let bounds = cx.debug_bounds(key);
    assert!(bounds.is_some(), "{key} is missing");
    bounds.unwrap_or_default()
}

fn advance(cx: &mut VisualTestContext, frames: usize) {
    for _ in 0..frames {
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.update(Window::simulate_next_frame);
        cx.run_until_parked();
    }
}

fn press(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_keystrokes(key);
    let keystroke = Keystroke {
        key: key.into(),
        ..Keystroke::default()
    };
    cx.simulate_event(KeyUpEvent { keystroke });
}

fn click(cx: &mut VisualTestContext, key: &'static str) {
    let at = rect(cx, key).center();
    cx.simulate_click(at, Modifiers::default());
}

fn next(cx: &mut VisualTestContext) {
    cx.update(Window::focus_next);
    cx.run_until_parked();
}

fn heard(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
        .split_whitespace()
        .collect()
}

struct Section {
    style: Theme,
    open: bool,
    disabled: bool,
    presses: usize,
    inner: usize,
}

impl Render for Section {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let inside = Controls::new(self.style)
            .button(
                "inside",
                "Inside",
                ButtonKind::Outline,
                cx.listener(|this, _, _, _| this.inner += 1),
            )
            .debug_selector(|| "inside".into());
        let content = div().h(px(CONTENT)).child(inside);
        let section = Collapsible::new(self.style, "Recovery codes", self.open)
            .disabled(self.disabled)
            .build(
                "codes",
                content,
                cx.listener(|this, open: &bool, _, cx| {
                    this.open = *open;
                    this.presses += 1;
                    cx.notify();
                }),
                window,
                cx,
            )
            .debug_selector(|| "codes".into());
        div().size_full().child(div().w(px(WIDTH)).child(section))
    }
}

struct App<'a> {
    view: gpui::Entity<Section>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, scale: f32, open: bool) -> Self {
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            Section {
                style: theme(false).with_motion_scale(scale),
                open,
                disabled: false,
                presses: 0,
                inner: 0,
            }
        });
        cx.simulate_resize(size(px(480.), px(320.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Section)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }
}

/// The panel at rest: the content with the padding below it.
fn full() -> Pixels {
    px(CONTENT + theme(false).metrics.disclosure.padding)
}

#[gpui::test]
fn the_panel_slides_both_ways_and_unmounts_once_closed(cx: &mut TestAppContext) {
    let app = App::new(cx, 1., false);
    let cx = app.cx;
    let row = rect(cx, "codes:trigger");
    assert_eq!(rect(cx, "codes"), row);
    assert!(cx.debug_bounds("codes:panel").is_none());

    click(cx, "codes:trigger");
    advance(cx, 1);
    let mut last = px(0.);
    for _ in 0..4 {
        advance(cx, 1);
        let panel = rect(cx, "codes:panel");
        assert_eq!(panel.top(), row.bottom());
        assert!(panel.size.height > last && panel.size.height < full());
        last = panel.size.height;
    }
    // It turns around from where it is.
    click(cx, "codes:trigger");
    let turned = rect(cx, "codes:panel").size.height;
    assert!((turned - last).abs() < px(16.), "{last:?} {turned:?}");
    advance(cx, 60);
    assert!(cx.debug_bounds("codes:panel").is_none());
    assert_eq!(rect(cx, "codes"), row);

    click(cx, "codes:trigger");
    advance(cx, 60);
    assert_eq!(rect(cx, "codes:panel").size.height, full());
    assert_eq!(cx.update(Window::simulate_next_frame), 0);
}

#[gpui::test]
fn it_jumps_when_motion_is_off_or_reduced(cx: &mut TestAppContext) {
    for (scale, reduce) in [(0., false), (1., true)] {
        cx.update(|cx| cx.set_reduce_motion(reduce));
        let app = App::new(cx, scale, false);
        let cx = app.cx;
        click(cx, "codes:trigger");
        assert_eq!(rect(cx, "codes:panel").size.height, full());
        click(cx, "codes:trigger");
        assert!(cx.debug_bounds("codes:panel").is_none());
        advance(cx, 2);
        assert_eq!(cx.update(Window::simulate_next_frame), 0);
    }
}

#[gpui::test]
fn enter_and_space_propose_the_other_state_until_it_is_disabled(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 0., false);
    next(app.cx);
    press(app.cx, "enter");
    app.view.read_with(app.cx, |s, _| assert!(s.open));
    press(app.cx, "space");
    app.view.read_with(app.cx, |s, _| assert!(!s.open));

    app.set(|s| s.disabled = true);
    click(app.cx, "codes:trigger");
    press(app.cx, "enter");
    app.view.read_with(app.cx, |s, _| assert_eq!(s.presses, 2));
    app.cx.update(Window::blur);
    next(app.cx);
    assert!(app.cx.update(|window, cx| window.focused(cx).is_none()));
}

#[gpui::test]
fn focus_leaves_a_closing_panel_and_cannot_return(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 1., true);
    next(app.cx);
    let trigger = app.cx.update(|window, cx| window.focused(cx));
    next(app.cx);
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx));
    assert_ne!(focused(app.cx), trigger);

    app.set(|s| s.open = false);
    advance(app.cx, 2);
    assert_eq!(focused(app.cx), trigger);
    next(app.cx);
    assert_eq!(focused(app.cx), trigger);
    // The panel is still on its way, and its button no longer reacts.
    click(app.cx, "inside");
    app.view.read_with(app.cx, |s, _| assert_eq!(s.inner, 0));
}

#[gpui::test]
fn the_row_reports_its_new_state_while_the_panel_leaves(cx: &mut TestAppContext) {
    let mut app = App::new(cx, 1., true);
    let tree = heard(app.cx);
    assert!(
        tree.contains(r#""role":"Region","label":"Recoverycodes""#),
        "{tree}"
    );
    let row =
        r#""role":"Button","on_action":["Click","Focus"],"label":"Recoverycodes","expanded":"#;
    assert!(tree.contains(&format!("{row}true")), "{tree}");
    app.set(|s| s.open = false);
    advance(app.cx, 2);
    assert!(app.cx.debug_bounds("codes:panel").is_some());
    let tree = heard(app.cx);
    assert!(tree.contains(&format!("{row}false")), "{tree}");
}

struct Questions {
    model: Model,
    sent: Vec<String>,
    note: gpui::Entity<Editor>,
}

impl Render for Questions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false).with_motion_scale(0.);
        let note = TextInput::new("note", "Note").build(style, &self.note, window, cx);
        let list = Accordion::new(style)
            .item("a", "First", div().h(px(20.)).child("One"))
            .item_enabled("b", "Second", div().h(px(20.)), false)
            .item("c", "Third", note)
            .level(2)
            .build(
                "list",
                &self.model,
                cx.listener(|this, key: &str, _, cx| {
                    this.model.on(&key.to_owned(), Input::Toggle);
                    this.sent.push(key.to_owned());
                    cx.notify();
                }),
                window,
                cx,
            );
        div().size_full().child(div().w(px(WIDTH)).child(list))
    }
}

fn questions(
    cx: &mut TestAppContext,
    model: Model,
) -> (gpui::Entity<Questions>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Questions {
            model,
            sent: Vec::new(),
            note: cx.new(|cx| Editor::new("", window, cx)),
        }
    });
    cx.simulate_resize(size(px(480.), px(480.)));
    cx.run_until_parked();
    (view, cx)
}

#[gpui::test]
fn one_open_section_closes_the_other_unless_many_may_open(cx: &mut TestAppContext) {
    for (model, open) in [(Model::single(), 1), (Model::new(), 2)] {
        let (view, cx) = questions(cx, model);
        click(cx, "list-a:trigger");
        click(cx, "list-b:trigger");
        click(cx, "list-c:trigger");
        view.read_with(cx, |this, _| {
            assert_eq!(this.sent, ["a", "c"]);
            assert_eq!(this.model.open().len(), open);
        });
        assert_eq!(cx.debug_bounds("list-a:panel").is_some(), open == 2);
        assert!(cx.debug_bounds("list-c:panel").is_some());
        // A hairline is between the sections and not after the last one.
        let line = theme(false).metrics.separator;
        let (second, third) = (rect(cx, "list-b:trigger"), rect(cx, "list-c:trigger"));
        assert_eq!(third.top() - second.bottom(), px(line));
    }
}

#[gpui::test]
fn tab_visits_open_content_and_typing_there_leaves_the_rows_alone(cx: &mut TestAppContext) {
    let mut model = Model::single();
    model.on(&"c".into(), Input::Open);
    let (view, cx) = questions(cx, model);
    let note = view.read_with(cx, |this, _| this.note.clone());
    next(cx);
    next(cx);
    next(cx);
    cx.update(|window, cx| assert!(note.focus_handle(cx).is_focused(window)));
    cx.simulate_input("a b");
    press(cx, "enter");
    view.read_with(cx, |this, cx| {
        assert_eq!(this.note.read(cx).text(), "a b");
        assert_eq!(this.sent.len(), 0);
    });
    let tree = heard(cx);
    for title in ["First", "Second", "Third"] {
        let heading = format!(r#""role":"Heading","label":"{title}","#);
        assert!(tree.contains(&heading), "{tree}");
    }
    assert_eq!(tree.matches(r#""level":2"#).count(), 3, "{tree}");
}
