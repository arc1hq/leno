#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, Modifiers, MouseButton, Pixels, Point, Render, TestAppContext,
    TouchDragEvent, TouchPhase, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{Rating, rating::Scale, theme};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct Review {
    score: Option<f32>,
    changes: Vec<Option<f32>>,
    previews: Vec<Option<f32>>,
    scale: Scale,
    refuse: bool,
    rtl: bool,
    disabled: bool,
    gone: bool,
    compact: bool,
}

impl Render for Review {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|this, score: &Option<f32>, _, cx| {
            this.changes.push(*score);
            if !this.refuse {
                this.score = *score;
            }
            cx.notify();
        });
        let preview = cx.listener(|this, score: &Option<f32>, _, _| this.previews.push(*score));
        let t = theme(false).with_motion_scale(0.);
        let rating = Rating::new(t, "rating", "Your rating")
            .scale(self.scale)
            .rtl(self.rtl)
            .disabled(self.disabled)
            .compact(self.compact)
            .on_preview(preview);
        let average = Rating::new(t, "average", "Average").display(3.7);
        let page = div().size_full().p(px(50.)).flex().flex_col();
        if self.gone {
            page.child(average)
        } else {
            page.child(rating.build(self.score, change, window, cx))
                .child(average)
                .child(div().id("after").size(px(10.)).focusable().tab_stop(true))
        }
    }
}

struct Page<'a> {
    view: Entity<Review>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Page<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&mut Review)) -> Self {
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            let mut review = Review {
                score: Some(2.),
                changes: Vec::new(),
                previews: Vec::new(),
                scale: Scale::new(5),
                refuse: false,
                rtl: false,
                disabled: false,
                gone: false,
                compact: false,
            };
            change(&mut review);
            review
        });
        cx.simulate_resize(size(px(480.), px(300.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut Review)) {
        self.view.update(self.cx, |view, cx| {
            change(view);
            cx.notify();
        });
        self.cx.run_until_parked();
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    /// A point at a score, a little before its end.
    fn at(&mut self, score: f32) -> Point<Pixels> {
        let row = self.rect("rating");
        let along = row.size.width * ((score - 0.1) / 5.);
        let x = if self.view.read_with(self.cx, |view, _| view.rtl) {
            row.right() - along
        } else {
            row.left() + along
        };
        point(x, row.center().y)
    }

    fn hover(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn down(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn drag(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn up(&mut self, at: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn click(&mut self, at: Point<Pixels>) {
        self.hover(at);
        self.down(at);
        self.up(at);
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn tab(&mut self) {
        self.cx.update(Window::focus_next);
        self.cx.run_until_parked();
    }

    fn score(&self) -> Option<f32> {
        self.view.read_with(self.cx, |view, _| view.score)
    }

    fn changes(&self) -> Vec<Option<f32>> {
        self.view.read_with(self.cx, |view, _| view.changes.clone())
    }

    /// The previews since the last call.
    fn previews(&mut self) -> Vec<Option<f32>> {
        self.view
            .update(self.cx, |view, _| std::mem::take(&mut view.previews))
    }

    /// How many stars are filled, from what is drawn.
    fn drawn(&mut self) -> f32 {
        let keys = [
            "rating-fill-0",
            "rating-fill-1",
            "rating-fill-2",
            "rating-fill-3",
            "rating-fill-4",
        ];
        let full = self.rect("rating").size.height.as_f32();
        let widths = keys.map(|key| self.rect(key).size.width.as_f32());
        widths.iter().sum::<f32>() / full
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        let tree = self.cx.update(|window, _| window.debug_a11y_tree_json());
        tree.unwrap_or_default()
    }

    fn hears(&mut self, part: &str) {
        let heard = self.heard();
        assert!(heard.contains(part), "{part} {heard}");
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.03
}

#[gpui::test]
fn the_pointer_previews_and_a_press_picks(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    assert!(near(page.drawn(), 2.));
    let four = page.at(4.);
    page.hover(four);
    assert!(near(page.drawn(), 4.));
    assert_eq!(page.score(), Some(2.));
    page.hover(point(px(5.), px(5.)));
    assert!(near(page.drawn(), 2.), "the saved score comes back");
    page.click(four);
    assert_eq!(page.changes(), [Some(4.)]);
    page.click(four);
    assert_eq!(page.score(), Some(4.), "only a clearable score goes away");
}

#[gpui::test]
fn halves_and_a_mirrored_row_follow_the_pointer(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| {
        view.scale = Scale::new(5).half(true);
        view.rtl = true;
    });
    let half = page.at(3.5);
    page.click(half);
    assert_eq!(page.score(), Some(3.5));
    let (row, star) = (page.rect("rating"), page.rect("rating-fill-0"));
    assert!(star.left() > row.center().x);
    page.keys("left");
    assert_eq!(page.score(), Some(4.));
}

#[gpui::test]
fn a_drag_changes_the_preview_and_escape_puts_it_back(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    let (one, five) = (page.at(1.), page.at(5.));
    page.down(one);
    page.drag(five);
    assert!(near(page.drawn(), 5.));
    page.keys("escape");
    assert!(near(page.drawn(), 2.));
    page.up(five);
    assert_eq!(page.changes(), []);
    page.down(one);
    page.drag(five);
    page.up(five);
    assert_eq!(page.changes(), [Some(5.)]);
    page.down(one);
    page.drag(point(px(400.), px(250.)));
    page.up(point(px(400.), px(250.)));
    assert_eq!(page.score(), Some(5.), "released away from the stars");
}

#[gpui::test]
fn a_finger_can_drag_the_score(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    let (one, four) = (page.at(1.), page.at(4.));
    for (phase, position) in [
        (TouchPhase::Started, one),
        (TouchPhase::Moved, four),
        (TouchPhase::Ended, four),
    ] {
        page.cx.simulate_event(TouchDragEvent {
            phase,
            start_position: one,
            position,
        });
    }
    page.cx.run_until_parked();
    assert_eq!(page.changes(), [Some(4.)]);
}

#[gpui::test]
fn keys_move_by_a_step_or_a_star_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.scale = Scale::new(5).half(true));
    page.tab();
    for (keys, score) in [
        ("right", 2.5),
        ("up", 3.),
        ("left", 2.5),
        ("pageup", 3.5),
        ("end", 5.),
        ("right", 5.),
        ("home", 0.5),
        ("delete", 0.5),
    ] {
        page.keys(keys);
        assert_eq!(page.score(), Some(score), "{keys}");
    }
}

#[gpui::test]
fn a_clearable_score_can_be_removed(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.scale = Scale::new(5).clearable(true));
    let two = page.at(2.);
    page.click(two);
    assert_eq!(page.score(), None);
    assert!(near(page.drawn(), 0.), "the stars empty at once");
    page.keys("right right");
    assert_eq!(page.score(), Some(2.));
    page.keys("backspace");
    assert_eq!(page.score(), None);
    page.hears("No rating");
}

#[gpui::test]
fn a_refused_score_keeps_the_saved_one(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.refuse = true);
    let four = page.at(4.);
    page.click(four);
    assert_eq!(page.changes(), [Some(4.)]);
    page.hover(point(px(5.), px(5.)));
    assert!(near(page.drawn(), 2.));
}

#[gpui::test]
fn it_reads_as_one_slider_and_the_average_as_a_meter(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    for part in [
        "Your rating",
        "2 of 5 stars",
        "\"Slider\"",
        "Average",
        "3.7 of 5 stars",
        "\"Meter\"",
    ] {
        page.hears(part);
    }
    page.tab();
    page.keys("right");
    page.hears("3 of 5 stars");
    page.tab();
    page.keys("right");
    assert_eq!(page.score(), Some(3.), "the average takes no focus");
}

#[gpui::test]
fn a_disabled_or_removed_rating_drops_the_press(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    let four = page.at(4.);
    page.down(four);
    page.set(|view| view.disabled = true);
    assert!(near(page.drawn(), 2.));
    page.up(four);
    page.click(four);
    page.tab();
    page.keys("right");
    assert_eq!(page.changes(), []);
    page.hears("Disabled");

    page.set(|view| view.disabled = false);
    page.down(four);
    page.set(|view| view.gone = true);
    page.up(four);
    page.set(|view| view.gone = false);
    page.hover(point(px(5.), px(5.)));
    assert!(near(page.drawn(), 2.));
    assert_eq!(page.changes(), []);
}

#[gpui::test]
fn density_sets_the_size_of_the_stars(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    assert_eq!(page.rect("rating").size, size(px(120.), px(20.)));
    page.set(|view| view.compact = true);
    assert_eq!(page.rect("rating").size, size(px(90.), px(16.)));
}

#[gpui::test]
fn a_key_shows_its_score_below_a_resting_pointer(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    let four = page.at(4.);
    page.hover(four);
    page.tab();
    page.keys("right");
    assert_eq!(page.score(), Some(3.));
    let drawn = page.drawn();
    assert!(near(drawn, 3.), "{drawn}");
    let (one, four) = (page.at(1.), page.at(4.));
    page.hover(one);
    assert!(near(page.drawn(), 1.), "another star previews");
    page.hover(four);
    assert!(near(page.drawn(), 4.));
}

#[gpui::test]
fn no_outline_lies_below_the_filled_part(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.score = Some(2.5));
    for rtl in [false, true] {
        page.set(|view| view.rtl = rtl);
        for (filled, rest) in [
            ("rating-fill-1", "rating-rest-1"),
            ("rating-fill-2", "rating-rest-2"),
            ("rating-fill-3", "rating-rest-3"),
        ] {
            let (filled, rest) = (page.rect(filled), page.rect(rest));
            let [left, right] = if rtl { [rest, filled] } else { [filled, rest] };
            assert_eq!(left.right(), right.left());
        }
    }
}

#[gpui::test]
fn the_app_hears_each_preview_once(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    let (one, four, away) = (page.at(1.), page.at(4.), point(px(5.), px(5.)));
    assert_eq!(page.previews(), []);
    page.hover(four);
    page.hover(four - point(px(2.), px(0.)));
    assert_eq!(page.previews(), [Some(4.)], "the same star is no news");
    page.hover(one);
    page.hover(away);
    assert_eq!(page.previews(), [Some(1.), None]);

    page.down(one);
    page.drag(four);
    page.keys("escape");
    assert_eq!(page.previews(), [Some(1.), Some(4.), None]);
    page.up(four);
    page.hover(away);
    page.previews();

    page.hover(four);
    page.keys("right");
    assert_eq!(page.previews(), [Some(4.), None], "a key shows its score");
    assert_eq!(page.changes(), [Some(3.)]);
}

#[gpui::test]
fn disabling_it_ends_the_preview_for_the_app(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    let four = page.at(4.);
    page.hover(four);
    assert_eq!(page.previews(), [Some(4.)]);
    page.set(|view| view.disabled = true);
    assert_eq!(page.previews(), [None]);
    page.hover(four - point(px(2.), px(0.)));
    assert_eq!(page.previews(), []);
}
