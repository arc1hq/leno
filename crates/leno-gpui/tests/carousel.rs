use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    Bounds, Context, Entity, FocusHandle, KeyUpEvent, Keystroke, Modifiers, MouseButton, Pixels,
    Point, Render, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, VisualTestContext, Window,
    div, point, prelude::*, px, size,
};
use leno_gpui::{
    Status,
    carousel::{Carousel, Options, Orientation, Pages},
    choices,
};

const WIDTH: f32 = 300.;
const GAP: f32 = 20.;
/// Where the pointer rests outside the carousel.
const AWAY: (f32, f32) = (470., 470.);

struct Fixture {
    root: FocusHandle,
    carousel: Carousel,
    options: Options,
    /// Keeps the page it has.
    refuses: bool,
    turns: Vec<usize>,
    pressed: Rc<Cell<usize>>,
}

const SLIDES: [&str; 5] = ["slide-0", "slide-1", "slide-2", "slide-3", "slide-4"];

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_turn = cx.listener(|this, page: &usize, _, _| {
            this.turns.push(*page);
            if !this.refuses {
                this.options.page = *page;
            }
        });
        let carousel = self.carousel.clone();
        let shown = carousel.bind(self.options, on_turn, window, cx);
        let pressed = self.pressed.clone();
        let viewport = div().id("viewport").w(px(WIDTH)).h(px(200.));
        let viewport = shown.viewport(
            viewport,
            |at, _, _| {
                let pressed = pressed.clone();
                let button = div().id("press").aria_label("Open").size_full();
                let button = choices::button(button, Status::Enabled, move |_, _, _| {
                    pressed.set(pressed.get() + 1);
                });
                div()
                    .debug_selector(move || SLIDES[at].into())
                    .size_full()
                    .child(button)
                    .into_any_element()
            },
            window,
            cx,
        );
        let button = |name: &'static str| div().id(name).aria_label(name).size(px(20.));
        let name = if carousel.is_playing() {
            "Pause"
        } else {
            "Play"
        };
        let region = div().id("photos").aria_label("Photos").child(viewport);
        let region = region
            .child(shown.previous(button("Previous")))
            .child(shown.next(button("Next")))
            .child(shown.play(button("play").aria_label(name)))
            .child(shown.dots("dots", "Slides", div(), |dot, _| dot.size(px(8.))));
        div()
            .size_full()
            .track_focus(&self.root)
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .child(shown.region(region))
            .child(button("outside").focusable().tab_stop(true))
    }
}

struct App<'a> {
    view: Entity<Fixture>,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, pages: Pages, page: usize) -> Self {
        Self::with(cx, pages, page, |_| {})
    }

    fn with(
        cx: &'a mut TestAppContext,
        pages: Pages,
        page: usize,
        change: impl FnOnce(&mut Options),
    ) -> Self {
        let mut options = Options {
            gap: GAP,
            settle: 0.,
            ..Options::new(pages, page)
        };
        change(&mut options);
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let root = cx.focus_handle();
            root.focus(window, cx);
            Fixture {
                root,
                carousel: Carousel::new(cx),
                options,
                refuses: false,
                turns: Vec::new(),
                pressed: Rc::default(),
            }
        });
        cx.simulate_resize(size(px(480.), px(480.)));
        cx.run_until_parked();
        let mut app = Self { view, cx };
        app.point(AWAY);
        app
    }

    fn point(&mut self, (x, y): (f32, f32)) {
        self.cx
            .simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn page(&self) -> usize {
        self.view.read_with(self.cx, |this, _| this.options.page)
    }

    fn turns(&self) -> Vec<usize> {
        self.view.read_with(self.cx, |this, _| this.turns.clone())
    }

    fn playing(&self) -> bool {
        self.view
            .read_with(self.cx, |this, _| this.carousel.is_playing())
    }

    fn rect(&mut self, slide: usize) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(SLIDES[slide]);
        assert!(bounds.is_some(), "slide {slide} is hidden");
        bounds.unwrap_or_default()
    }

    /// Where a slide starts, or none while it is hidden.
    fn left(&mut self, slide: usize) -> Option<f32> {
        let bounds = self.cx.debug_bounds(SLIDES[slide])?;
        Some(bounds.left().as_f32())
    }

    fn keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            // Buttons act when the key goes up.
            if let Ok(keystroke) = Keystroke::parse(key) {
                self.cx.simulate_event(KeyUpEvent { keystroke });
            }
            self.cx.run_until_parked();
        }
    }

    fn wait(&mut self, millis: u64) {
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(millis));
        self.cx.run_until_parked();
    }

    fn down(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    }

    fn drag(&mut self, to: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    }

    fn up(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Drags slowly from the middle of the slides.
    fn swipe(&mut self, dx: f32, dy: f32) {
        let from = point(px(150.), px(100.));
        self.down(from);
        for part in [0.5, 1.] {
            self.wait(400);
            self.drag(from + point(px(dx * part), px(dy * part)));
        }
        self.wait(400);
        self.up(from + point(px(dx), px(dy)));
    }

    fn scroll(&mut self, dx: f32, dy: f32, touch_phase: TouchPhase) {
        self.cx.simulate_event(ScrollEvent {
            position: point(px(150.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
            touch_phase,
            ..ScrollEvent::default()
        });
        self.cx.run_until_parked();
    }

    /// The accessibility tree without spaces.
    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }

    fn focused_slide(&mut self) -> Option<usize> {
        let carousel = self
            .view
            .read_with(self.cx, |this, _| this.carousel.clone());
        self.cx.update(|window, cx| {
            (0..SLIDES.len()).find(|at| {
                let focus = carousel.slide_focus(*at);
                focus.is_some_and(|focus| focus.contains_focused(window, cx))
            })
        })
    }
}

#[gpui::test]
fn slides_fill_the_viewport_with_a_gap_between(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5).view(2), 0);
    let (first, second) = (app.rect(0), app.rect(1));
    assert_eq!(first.left(), px(0.));
    assert_eq!(first.size, size(px(140.), px(200.)));
    assert_eq!(second.left(), px(160.));
    assert_eq!(second.right(), px(WIDTH));
}

#[gpui::test]
fn buttons_turn_pages_and_end_at_the_last(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), 0);
    app.keys("tab tab tab");
    app.keys("enter");
    assert_eq!(app.page(), 1);
    assert_eq!(app.rect(1).left(), px(0.));
    app.keys("enter enter");
    assert_eq!(app.turns(), [1, 2], "no page after the last");
    assert!(app.focused_slide().is_none(), "the button keeps its focus");
}

#[gpui::test]
fn tab_reaches_only_the_slides_in_view(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5).view(2), 1);
    let mut seen = Vec::new();
    for _ in 0..3 {
        app.keys("tab");
        seen.push(app.focused_slide());
    }
    assert_eq!(seen, [Some(2), Some(3), None]);
}

#[gpui::test]
fn focus_in_a_slide_that_leaves_moves_to_the_new_one(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5), 0);
    app.keys("tab");
    assert_eq!(app.focused_slide(), Some(0));
    app.keys("right");
    assert_eq!((app.page(), app.focused_slide()), (1, Some(1)));
    app.keys("end");
    assert_eq!((app.page(), app.focused_slide()), (4, Some(4)));
    app.keys("home left");
    assert_eq!(app.page(), 0);
}

#[gpui::test]
fn removed_slides_take_neither_the_page_nor_the_focus_along(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5), 4);
    app.keys("tab");
    assert_eq!(app.focused_slide(), Some(4));
    app.view.update(app.cx, |this, cx| {
        this.options.pages = Pages::new(3);
        cx.notify();
    });
    app.cx.run_until_parked();
    assert_eq!(app.focused_slide(), Some(2));
    assert_eq!(app.rect(2).left(), px(0.));
}

#[gpui::test]
fn the_dots_are_one_tab_stop_with_arrows(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), 0);
    app.keys("tab tab tab tab tab");
    app.keys("right");
    assert_eq!(app.page(), 1);
    app.keys("right right");
    assert_eq!(app.page(), 0, "the dots go around");
    app.keys("tab right");
    assert_eq!(app.page(), 0, "the next stop is outside");
}

#[gpui::test]
fn a_drag_settles_on_the_nearest_page(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), 0);
    app.swipe(-100., 0.);
    assert_eq!(app.turns(), [] as [usize; 0]);
    assert_eq!(app.rect(0).left(), px(0.));
    app.swipe(-200., 0.);
    assert_eq!(app.turns(), [1]);
    assert_eq!(app.rect(1).left(), px(0.));
}

#[gpui::test]
fn a_drag_moves_the_slides_and_presses_nothing_in_them(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), 0);
    let (from, to) = (point(px(150.), px(100.)), point(px(90.), px(100.)));
    app.down(from);
    app.wait(400);
    app.drag(to);
    app.cx.run_until_parked();
    assert_eq!(app.left(0), Some(-60.));
    assert_eq!(app.left(1), Some(WIDTH + GAP - 60.));
    app.wait(400);
    app.up(to);
    let pressed = app.view.read_with(app.cx, |this, _| this.pressed.clone());
    assert_eq!(pressed.get(), 0);

    app.down(from);
    app.up(from);
    assert_eq!(pressed.get(), 1, "a press without a drag still counts");
}

#[gpui::test]
fn escape_puts_a_drag_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), 0);
    app.down(point(px(150.), px(100.)));
    app.wait(400);
    app.drag(point(px(-100.), px(100.)));
    app.keys("escape");
    assert_eq!(app.rect(0).left(), px(0.));
    app.up(point(px(-100.), px(100.)));
    assert_eq!(app.turns(), [] as [usize; 0]);
}

#[gpui::test]
fn a_refused_page_moves_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), 0);
    app.view.update(app.cx, |this, _| this.refuses = true);
    app.swipe(-200., 0.);
    app.keys("tab right");
    assert_eq!(app.turns(), [1, 1]);
    assert_eq!(app.rect(0).left(), px(0.));
}

#[gpui::test]
fn a_trackpad_turns_one_page_and_ignores_the_momentum(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5), 0);
    app.scroll(-10., 0., TouchPhase::Started);
    app.wait(20);
    app.scroll(-60., 0., TouchPhase::Moved);
    app.scroll(0., 0., TouchPhase::Ended);
    app.scroll(-90., 0., TouchPhase::Moved);
    assert_eq!(app.turns(), [1]);

    app.scroll(0., -50., TouchPhase::Started);
    app.scroll(-200., 0., TouchPhase::Moved);
    app.scroll(0., 0., TouchPhase::Ended);
    assert_eq!(app.turns(), [1], "scrolling across stays with the page");
}

#[gpui::test]
fn a_trackpad_that_never_ends_settles(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(5), 0);
    app.scroll(-200., 0., TouchPhase::Started);
    assert_eq!(app.turns(), [] as [usize; 0]);
    app.wait(900);
    assert_eq!(app.turns(), [1]);
}

#[gpui::test]
fn right_to_left_mirrors_slides_keys_and_drags(cx: &mut TestAppContext) {
    let pages = Pages::new(5).view(2);
    let mut app = App::with(cx, pages, 0, |options| options.rtl = true);
    assert_eq!(app.rect(0).right(), px(WIDTH));
    assert_eq!(app.rect(1).left(), px(0.));
    app.keys("tab left");
    assert_eq!(app.page(), 1);
    app.keys("right");
    assert_eq!(app.page(), 0);
    app.swipe(250., 0.);
    assert_eq!(app.page(), 1);
    assert_eq!(app.rect(2).right(), px(WIDTH));
}

#[gpui::test]
fn vertical_slides_stack(cx: &mut TestAppContext) {
    let vertical = |options: &mut Options| options.orientation = Orientation::Vertical;
    let mut app = App::with(cx, Pages::new(3), 0, vertical);
    assert_eq!(app.rect(0).size, size(px(WIDTH), px(200.)));
    app.keys("tab right");
    assert_eq!(app.page(), 0);
    app.keys("down");
    assert_eq!(app.page(), 1);
    assert_eq!(app.rect(1).top(), px(0.));
    app.swipe(0., -150.);
    assert_eq!(app.page(), 2);
}

#[gpui::test]
fn looping_goes_on_past_the_end(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(2).looping(true), 1);
    app.down(point(px(150.), px(100.)));
    app.wait(400);
    app.drag(point(px(50.), px(100.)));
    app.cx.run_until_parked();
    assert_eq!(
        app.left(0),
        Some(WIDTH + GAP - 100.),
        "the first one follows"
    );
    app.up(point(px(50.), px(100.)));
    app.keys("tab right");
    assert_eq!(app.page(), 0);
}

#[gpui::test]
fn slides_glide_to_the_page(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Pages::new(3), 0, |options| options.settle = 0.4);
    app.keys("tab right");
    assert_eq!(app.page(), 1);
    app.wait(100);
    app.cx.update(|window, _| window.refresh());
    app.cx.run_until_parked();
    let left = app.rect(1).left();
    assert!(left > px(0.) && left < px(WIDTH), "{left:?}");
    app.wait(3000);
    app.cx.update(|window, _| window.refresh());
    app.cx.run_until_parked();
    assert_eq!(app.rect(1).left(), px(0.));
}

fn autoplay(options: &mut Options) {
    options.autoplay = Some(Duration::from_secs(5));
}

#[gpui::test]
fn autoplay_turns_pages_and_starts_over(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Pages::new(3), 1, autoplay);
    assert!(app.playing());
    app.wait(4900);
    assert_eq!(app.turns(), [] as [usize; 0]);
    app.wait(200);
    assert_eq!(app.turns(), [2]);
    app.wait(5000);
    assert_eq!(app.turns(), [2, 0]);
    assert!(
        !app.heard().contains(r#""role":"Status""#),
        "it stays silent"
    );
}

#[gpui::test]
fn autoplay_goes_on_after_an_app_refuses_without_drawing(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Pages::new(3), 0, autoplay);
    app.view.update(app.cx, |this, _| this.refuses = true);
    app.wait(5100);
    assert_eq!(app.turns(), [1]);
    assert_eq!(app.left(0), Some(0.), "the slides move back");
    app.wait(5000);
    assert_eq!(app.turns(), [1, 1], "it asks for the same page again");
}

#[gpui::test]
fn the_pointer_makes_autoplay_wait(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Pages::new(3), 0, autoplay);
    app.wait(3000);
    app.point((50., 50.));
    app.wait(20_000);
    assert_eq!(app.turns(), [] as [usize; 0]);
    assert!(app.playing());
    app.point(AWAY);
    app.wait(2100);
    assert_eq!(app.turns(), [1], "it had two seconds left");
}

#[gpui::test]
fn keyboard_focus_stops_autoplay_and_its_button_starts_it(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Pages::new(3), 0, autoplay);
    app.keys("tab");
    assert!(!app.playing());
    app.wait(20_000);
    assert_eq!(app.turns(), [] as [usize; 0]);
    app.keys("tab tab tab");
    app.keys("enter");
    assert!(app.playing());
    app.wait(5100);
    assert_eq!(app.turns(), [1]);
    app.keys("enter");
    assert!(!app.playing());
}

#[gpui::test]
fn turning_a_page_stops_autoplay(cx: &mut TestAppContext) {
    let mut app = App::with(cx, Pages::new(3), 0, autoplay);
    app.swipe(-200., 0.);
    assert_eq!(app.turns(), [1]);
    assert!(!app.playing());
}

#[gpui::test]
fn less_motion_never_starts_autoplay(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let mut app = App::with(cx, Pages::new(3), 0, autoplay);
    app.wait(20_000);
    assert!(!app.playing());
    assert_eq!(app.turns(), [] as [usize; 0]);
}

#[gpui::test]
fn people_hear_the_slides_they_turn_to(cx: &mut TestAppContext) {
    let mut app = App::new(cx, Pages::new(3), 0);
    let before = app.heard();
    for words in [
        r#""role":"Region","on_action":["Focus"],"label":"Photos","role_description":"carousel""#,
        r#""label":"1of3","role_description":"slide""#,
        r#""label":"Previous","description":"Unavailable""#,
        r#""role":"Tab","on_action":["Click","Focus"],"label":"Slide1of3","selected":true"#,
    ] {
        assert!(before.contains(words), "{words} is not in {before}");
    }
    let said = |page: usize| format!(r#""role":"Status","label":"Slide{page}of3""#);
    assert!(!before.contains(r#""role":"Status""#));
    app.keys("tab right");
    assert!(app.heard().contains(&said(2)));
    app.swipe(-200., 0.);
    assert!(app.heard().contains(&said(3)));
}
