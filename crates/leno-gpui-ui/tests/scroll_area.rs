#![cfg(test)]

use std::time::Duration;

use gpui::{
    Bounds, Context, Modifiers, MouseButton, Pixels, Point, Render, ScrollDelta, ScrollEvent,
    TestAppContext, TouchDragEvent, TouchPhase, VisualTestContext, Window, div, point, prelude::*,
    px, size,
};
use leno_gpui_ui::{
    Orientation, ScrollArea, Theme,
    scroll_area::{Axis, Model},
    theme,
};

const VIEW: f32 = 100.;
const LEFT: f32 = 50.;

struct Page {
    style: Theme,
    model: Model,
    axis: Axis,
    content: (f32, f32),
    rtl: bool,
    field: gpui::FocusHandle,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (width, height) = self.content;
        let field = div().id("field").size(px(10.)).track_focus(&self.field);
        let content = div().w(px(width)).h(px(height)).child(field);
        let area = ScrollArea::new(self.style)
            .axis(self.axis)
            .label("Cities")
            .rtl(self.rtl)
            .build(&self.model, content, window, cx);
        div()
            .size_full()
            .p(px(LEFT))
            .child(div().size(px(VIEW)).child(area))
    }
}

struct App<'a> {
    view: gpui::Entity<Page>,
    model: Model,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, axis: Axis, content: (f32, f32)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            Page {
                style: theme(false).with_motion_scale(0.),
                model: Model::new("cities", cx),
                axis,
                content,
                rtl: false,
                field: cx.focus_handle(),
            }
        });
        cx.simulate_resize(size(px(480.), px(320.)));
        cx.run_until_parked();
        let model = view.read_with(cx, |this, _| this.model.clone());
        Self { view, model, cx }
    }

    fn tall(cx: &'a mut TestAppContext) -> Self {
        Self::new(cx, Axis::Vertical, (VIEW, 400.))
    }

    fn set(&mut self, change: impl FnOnce(&mut Page)) {
        self.view.update(self.cx, |this, cx| {
            change(this);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn offset(&self) -> f32 {
        self.model.offset(Orientation::Vertical)
    }

    fn hover(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn drag(&mut self, to: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn down(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn up(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn wheel(&mut self, y: f32) {
        self.cx.simulate_event(ScrollEvent {
            position: inside(),
            delta: ScrollDelta::Pixels(point(px(0.), px(y))),
            ..ScrollEvent::default()
        });
        self.cx.run_until_parked();
    }

    fn thumb(&mut self) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds("cities-thumb-y");
        assert!(bounds.is_some(), "no thumb");
        bounds.unwrap_or_default()
    }

    fn shows_bar(&mut self) -> bool {
        self.cx.debug_bounds("cities-thumb-y").is_some()
    }

    fn focused(&mut self) -> bool {
        let handle = self.model.focus_handle().clone();
        self.cx.update(|window, _| handle.is_focused(window))
    }
}

fn inside() -> Point<Pixels> {
    point(px(LEFT + 20.), px(LEFT + 50.))
}

#[gpui::test]
fn the_bar_shows_on_hover_and_lingers_after_a_scroll(cx: &mut TestAppContext) {
    let mut app = App::tall(cx);
    assert!(!app.shows_bar());
    app.hover(inside());
    let (thumb, m) = (app.thumb(), theme(false).metrics.scroll_area);
    assert_eq!(thumb.right(), px(LEFT + VIEW - m.inset));
    assert_eq!(thumb.top(), px(LEFT + m.inset));
    assert_eq!(thumb.size, size(px(m.thumb), px(m.least)));
    app.hover(point(px(10.), px(10.)));
    assert!(!app.shows_bar());

    app.wheel(-300.);
    assert!((app.offset() - 300.).abs() < 0.01);
    app.hover(point(px(10.), px(10.)));
    let thumb = app.thumb();
    assert_eq!(thumb.bottom(), px(LEFT + VIEW - m.inset));
    app.cx.executor().advance_clock(Duration::from_millis(900));
    app.cx.run_until_parked();
    assert!(!app.shows_bar());
    assert_eq!(app.cx.update(Window::simulate_next_frame), 0);
}

#[gpui::test]
fn dragging_the_thumb_continues_outside_and_ends_on_release(cx: &mut TestAppContext) {
    let mut app = App::tall(cx);
    app.hover(inside());
    let at = app.thumb().center();
    app.down(at);
    // The thumb has 72 pixels of travel for 300 of content.
    app.drag(at + point(px(0.), px(36.)));
    assert!((app.offset() - 150.).abs() < 0.1, "{}", app.offset());
    app.drag(at + point(px(200.), px(90.)));
    assert!((app.offset() - 300.).abs() < 0.1, "{}", app.offset());
    assert!(app.shows_bar());
    app.drag(at);
    assert!(app.offset() < 0.1);
    app.up(at);
    app.hover(at + point(px(0.), px(36.)));
    assert!(app.offset() < 0.1);
}

#[gpui::test]
fn a_touch_after_a_key_drags_the_thumb(cx: &mut TestAppContext) {
    let mut app = App::tall(cx);
    app.down(inside());
    app.up(inside());
    app.cx.simulate_keystrokes("down up");
    app.cx.run_until_parked();
    let at = app.thumb().center();
    for (phase, y) in [
        (TouchPhase::Started, 0.),
        (TouchPhase::Moved, 36.),
        (TouchPhase::Ended, 36.),
    ] {
        app.cx.simulate_event(TouchDragEvent {
            position: at + point(px(0.), px(y)),
            start_position: at,
            phase,
        });
        app.cx.run_until_parked();
    }
    assert!((app.offset() - 150.).abs() < 0.1, "{}", app.offset());
}

#[gpui::test]
fn a_press_beside_the_thumb_moves_one_page(cx: &mut TestAppContext) {
    let mut app = App::tall(cx);
    app.hover(inside());
    let x = app.thumb().center().x;
    let press = |app: &mut App, y| {
        let at = point(x, px(y));
        app.down(at);
        app.up(at);
    };
    press(&mut app, LEFT + VIEW - 4.);
    assert!((app.offset() - 90.).abs() < 0.1, "{}", app.offset());
    press(&mut app, LEFT + 4.);
    assert!(app.offset() < 0.1);
}

#[gpui::test]
fn keys_scroll_and_the_tab_stop_follows_the_overflow(cx: &mut TestAppContext) {
    let mut app = App::tall(cx);
    app.cx.update(Window::focus_next);
    app.cx.run_until_parked();
    assert!(app.focused());
    for (key, offset) in [
        ("down", 40.),
        ("pagedown", 130.),
        ("space", 220.),
        ("shift-space", 130.),
        ("pageup", 40.),
        ("up", 0.),
        ("end", 300.),
        ("down", 300.),
        ("home", 0.),
        ("right", 0.),
    ] {
        app.cx.simulate_keystrokes(key);
        assert!(
            (app.offset() - offset).abs() < 0.1,
            "{key} {}",
            app.offset()
        );
    }
    app.cx.update(Window::blur);
    app.set(|this| this.content = (VIEW, 60.));
    app.cx.update(Window::focus_next);
    app.cx.run_until_parked();
    assert!(!app.focused());
    app.hover(inside());
    assert!(!app.shows_bar());
}

#[gpui::test]
fn both_axes_leave_the_corner_free_and_rtl_moves_the_bar(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Axis::Both, (300., 300.));
    app.hover(inside());
    app.cx.simulate_keystrokes("tab");
    app.model.set_offset(Orientation::Vertical, 200.);
    app.model.set_offset(Orientation::Horizontal, 200.);
    app.set(|_| {});
    let (down, across) = (app.thumb(), app.cx.debug_bounds("cities-thumb-x"));
    let across = across.unwrap_or_default();
    assert!(!down.intersects(&across), "{down:?} {across:?}");
    assert!(across.right() <= down.left() && down.bottom() <= across.top());

    app.set(|this| this.rtl = true);
    let (down, across) = (app.thumb(), app.cx.debug_bounds("cities-thumb-x"));
    let m = theme(false).metrics.scroll_area;
    assert_eq!(down.left(), px(LEFT + m.inset));
    assert!(across.unwrap_or_default().left() >= down.right());
}

#[gpui::test]
fn only_edges_with_more_content_fade(cx: &mut TestAppContext) {
    let mut app = App::tall(cx);
    let fades = |app: &mut App| -> Vec<f32> {
        app.cx.update(|window, _| {
            let scale = window.scale_factor();
            let quads = window.painted_quads().into_iter();
            quads
                .filter(|quad| quad.background.as_solid().is_none())
                .map(|quad| quad.content_mask.bounds.origin.y.0 / scale - LEFT)
                .collect()
        })
    };
    let fade = theme(false).metrics.scroll_area.fade;
    assert_eq!(fades(&mut app), [VIEW - fade]);
    app.wheel(-150.);
    assert_eq!(fades(&mut app), [0., VIEW - fade]);
    app.wheel(-150.);
    assert_eq!(fades(&mut app), [0.]);
    app.set(|this| this.content = (VIEW, 60.));
    assert_eq!(fades(&mut app).len(), 0);
}

#[gpui::test]
fn space_belongs_to_the_content_that_has_focus(cx: &mut TestAppContext) {
    let app = App::tall(cx);
    let field = app.view.read_with(app.cx, |page, _| page.field.clone());
    app.cx.update(|window, cx| field.focus(window, cx));
    app.cx.simulate_keystrokes("space");
    assert!(app.offset().abs() < f32::EPSILON);
    app.cx.simulate_keystrokes("pagedown");
    assert!(app.offset() > 0., "other keys still scroll around it");
}

#[gpui::test]
fn right_to_left_starts_at_the_right_end(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Axis::Horizontal, (VIEW, VIEW));
    app.set(|this| this.rtl = true);
    let across = |app: &App| app.model.offset(Orientation::Horizontal);
    assert!(across(&app).abs() < f32::EPSILON);
    for width in [300., 400.] {
        app.set(|this| this.content.0 = width);
        assert!((across(&app) - (width - VIEW)).abs() < 0.1, "{width}");
    }
    app.model.set_offset(Orientation::Horizontal, 120.);
    for width in [400., 500.] {
        app.set(|this| this.content.0 = width);
        assert!((across(&app) - 120.).abs() < 0.1, "scrolled away from it");
    }
}
