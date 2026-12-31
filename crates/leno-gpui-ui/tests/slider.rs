use gpui::{
    Bounds, Context, Modifiers, MouseButton, Pixels, Point, Render, TestAppContext, TouchDragEvent,
    TouchPhase, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui_ui::{
    Orientation, Slider,
    slider::{Model, Steps},
    theme,
    theme::SLIDER,
};

const WIDTH: f32 = 212.;

struct Fixture {
    model: Model,
    names: Vec<&'static str>,
    changes: Vec<Vec<f32>>,
    commits: Vec<Vec<f32>>,
}

impl Render for Fixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let slider = Slider::new(theme(false), "Price")
            .thumbs(self.names.iter().copied())
            .value_text(|value| format!("${value}"))
            .on_change(cx.listener(|this, values: &[f32], _, _| {
                this.changes.push(values.to_vec());
            }))
            .on_commit(cx.listener(|this, values: &[f32], _, _| {
                this.commits.push(values.to_vec());
            }))
            .build(&self.model, window, cx);
        div()
            .size_full()
            .p(px(50.))
            .child(div().size(px(WIDTH)).child(slider))
    }
}

struct App<'a> {
    view: gpui::Entity<Fixture>,
    model: Model,
    cx: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, values: &[f32], change: impl FnOnce(&Model)) -> Self {
        let (view, cx) = cx.add_window_view(|window, cx| {
            window.activate_window();
            let model = Model::new("price", Steps::new(0., 100., 1.), values, cx);
            change(&model);
            let names = if values.len() > 1 {
                vec!["Minimum", "Maximum"]
            } else {
                Vec::new()
            };
            Fixture {
                model,
                names,
                changes: Vec::new(),
                commits: Vec::new(),
            }
        });
        cx.simulate_resize(size(px(480.), px(480.)));
        cx.run_until_parked();
        let model = view.read_with(cx, |this, _| this.model.clone());
        Self { view, model, cx }
    }

    fn rect(&mut self, key: &'static str) -> Bounds<Pixels> {
        let bounds = self.cx.debug_bounds(key);
        assert!(bounds.is_some(), "{key} is missing");
        bounds.unwrap_or_default()
    }

    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) {
        self.cx
            .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        self.cx
            .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    }

    fn sent(&self) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
        self.view.read_with(self.cx, |this, _| {
            (this.changes.clone(), this.commits.clone())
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
fn thumbs_stop_at_the_ends_and_the_range_reaches_their_centers(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[0.], |_| {});
    let track = app.rect("price");
    assert_eq!(track.size, size(px(WIDTH), px(SLIDER.thumb)));
    let face = app.rect("price-thumb-0-face");
    assert_eq!(face.size, size(px(SLIDER.thumb), px(SLIDER.thumb)));
    assert_eq!((face.left(), face.top()), (track.left(), track.top()));

    app.drag(face.center(), point(px(900.), px(300.)));
    let (face, range) = (app.rect("price-thumb-0-face"), app.rect("price-range"));
    assert_eq!(face.right(), track.right());
    assert_eq!(
        (range.left(), range.right()),
        (track.left(), face.center().x)
    );
    assert_eq!(range.size.height, px(SLIDER.track));
    assert_eq!(range.center().y, track.center().y);
    assert_eq!(app.sent(), (vec![vec![100.]], vec![vec![100.]]));
}

#[gpui::test]
fn two_thumbs_bound_the_range_and_carry_their_own_names(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[25., 75.], |_| {});
    let range = app.rect("price-range");
    assert_eq!(range.left(), app.rect("price-thumb-0-face").center().x);
    assert_eq!(range.right(), app.rect("price-thumb-1-face").center().x);
    let heard = app.heard();
    for part in [
        "\"label\":\"Price\"",
        "\"label\":\"Minimum\"",
        "\"label\":\"Maximum\"",
        "\"value\":\"$25\"",
        "\"value\":\"$75\"",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
}

#[gpui::test]
fn the_hit_area_reaches_past_the_thumb(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let face = app.rect("price-thumb-0-face");
    let edge = point(face.center().x, face.bottom() + px(SLIDER.reach - 1.));
    app.drag(edge, edge + point(px(20.), px(0.)));
    assert_eq!(app.model.values(), [60.]);
    let outside = edge + point(px(20.), px(2.));
    app.drag(outside, outside + point(px(20.), px(0.)));
    assert_eq!(app.model.values(), [60.]);
}

#[gpui::test]
fn the_keyboard_changes_and_commits_and_a_cancelled_drag_does_not(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let from = app.rect("price-thumb-0-face").center();
    app.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    app.cx.simulate_mouse_move(
        from + point(px(20.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    app.cx.simulate_keystrokes("escape");
    assert_eq!(app.sent(), (vec![vec![60.], vec![50.]], vec![]));
    app.cx.simulate_keystrokes("right");
    assert_eq!(app.sent().1, [[51.]]);
}

#[gpui::test]
fn a_touch_after_a_key_moves_the_thumb(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |_| {});
    let from = app.rect("price-thumb-0-face").center();
    app.drag(from, from);
    app.cx.simulate_keystrokes("right left");
    for (phase, x) in [
        (TouchPhase::Started, 0.),
        (TouchPhase::Moved, 20.),
        (TouchPhase::Ended, 20.),
    ] {
        app.cx.simulate_event(TouchDragEvent {
            position: from + point(px(x), px(0.)),
            start_position: from,
            phase,
        });
        app.cx.run_until_parked();
    }
    assert_eq!(app.sent().1.last(), Some(&vec![60.]));
}

#[gpui::test]
fn vertical_and_mirrored_sliders_fill_from_their_own_start(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[25.], |model| {
        model.set_orientation(Orientation::Vertical);
    });
    let (track, face) = (app.rect("price"), app.rect("price-thumb-0-face"));
    assert_eq!(track.size, size(px(SLIDER.thumb), px(WIDTH)));
    assert_eq!(face.center().x, track.center().x);
    assert_eq!(
        track.bottom() - face.center().y,
        px(SLIDER.thumb / 2. + 50.)
    );
    let range = app.rect("price-range");
    assert_eq!(
        (range.top(), range.bottom()),
        (face.center().y, track.bottom())
    );

    let mut app = App::new(cx, &[25.], |model| model.set_rtl(true));
    let (track, face) = (app.rect("price"), app.rect("price-thumb-0-face"));
    let range = app.rect("price-range");
    assert_eq!(
        (range.left(), range.right()),
        (face.center().x, track.right())
    );
}

#[gpui::test]
fn a_disabled_slider_ignores_the_pointer(cx: &mut TestAppContext) {
    let mut app = App::new(cx, &[50.], |model| model.set_disabled(true));
    let from = app.rect("price-thumb-0-face").center();
    app.drag(from, from + point(px(40.), px(0.)));
    assert_eq!(app.model.values(), [50.]);
    assert!(app.heard().contains("\"description\":\"Disabled\""));
}
