//! Clips on two tracks of a video, which run from left to right.
#![cfg(test)]

use std::rc::Rc;

use gpui::{
    Bounds, Context, Focusable, Modifiers, MouseButton, Pixels, Point, Render, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use leno_gpui::{
    scroll_area::{self, Orientation},
    spans::{Axis, NEW, Options, Scale, Sheet, Span, Spans},
};

const SECOND: f32 = 10.;

struct Video {
    model: Spans,
    clips: Vec<Span>,
    rtl: bool,
    changes: usize,
}

impl Render for Video {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut sheet = Sheet::new(
            Scale {
                max: 120.,
                axis: Axis::Horizontal,
                overlap: false,
                rtl: self.rtl,
                ..Scale::default()
            },
            "picture",
        );
        sheet.tracks.push(("sound".into(), 1.));
        sheet.draws = true;
        let view = cx.entity();
        let options = Options {
            name: "Video".into(),
            item: "clip".into(),
            hint: "".into(),
            sheets: vec![sheet],
            spans: self.clips.clone(),
            disabled: false,
            label: Rc::new(|span| format!("{} on {}", span.id, span.track).into()),
            words: None,
            change: Some(Rc::new(move |change, _, cx| {
                view.update(cx, |video, cx| {
                    video.changes += 1;
                    let mut span = change.span.clone();
                    video.clips.retain(|clip| clip.id != span.id);
                    if span.id == NEW {
                        span.id = "added".into();
                    }
                    video.clips.push(span);
                    cx.notify();
                });
                Ok(())
            })),
            open: None,
        };
        let parts = self.model.layout(options, window, cx);
        let pieces = parts.pieces(0);
        let pieces = pieces.iter().map(|piece| {
            let id = piece.span.id.clone();
            let el = div().id(id.clone()).debug_selector(|| id);
            parts.span(el, 0, piece)
        });
        let surface = div()
            .id("tracks")
            .debug_selector(|| "tracks".into())
            .relative()
            .flex_none()
            .w(px(120. * SECOND))
            .h(px(80.))
            .children(pieces.collect::<Vec<_>>());
        let scrolls = div()
            .id("view")
            .size_full()
            .flex()
            .child(parts.surface(surface, 0));
        let scrolls = self
            .model
            .area()
            .view(scrolls, scroll_area::Axis::Horizontal);
        parts
            .root(div().id("video").w(px(400.)).h(px(80.)))
            .child(scrolls)
    }
}

type View = gpui::Entity<Video>;

fn open(cx: &mut TestAppContext, rtl: bool) -> (View, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Video {
        model: Spans::new(cx),
        clips: vec![
            Span::new("intro", "picture", 0., 10.),
            Span::new("scene", "picture", 20., 30.),
            Span::new("song", "sound", 5., 15.),
        ],
        rtl,
        changes: 0,
    });
    cx.simulate_resize(size(px(400.), px(200.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn drag(cx: &mut VisualTestContext, from: (f32, f32), to: (f32, f32)) {
    let [from, to] = [from, to].map(|(x, y)| point(px(x), px(y)));
    press(cx, from);
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    release(cx, to);
}

fn press(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    for key in keys.split(' ') {
        cx.simulate_keystrokes(key);
        // A Mac takes a fast second press for a repeat of a held key.
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
    }
}

fn clip(view: &View, cx: &VisualTestContext, id: &str) -> Option<(String, f64, f64)> {
    view.read_with(cx, |video, _| {
        let clip = video.clips.iter().find(|clip| clip.id == id)?;
        Some((clip.track.clone(), clip.start, clip.end))
    })
}

fn on(track: &str, start: f64, end: f64) -> (String, f64, f64) {
    (track.to_owned(), start, end)
}

fn offset(view: &View, cx: &VisualTestContext) -> f32 {
    view.read_with(cx, |video, _| {
        video.model.area().offset(Orientation::Horizontal)
    })
}

fn bounds(cx: &mut VisualTestContext, id: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(id).unwrap()
}

#[gpui::test]
fn a_clip_moves_along_and_between_tracks_and_both_ends_resize_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, false);
    drag(cx, (250., 20.), (280., 60.));
    assert_eq!(clip(&view, cx, "scene"), Some(on("sound", 23., 33.)));
    drag(cx, (328., 60.), (358., 60.));
    assert_eq!(clip(&view, cx, "scene"), Some(on("sound", 23., 36.)));
    drag(cx, (232., 60.), (202., 60.));
    assert_eq!(clip(&view, cx, "scene"), Some(on("sound", 20., 36.)));
    drag(cx, (150., 20.), (195., 20.));
    assert_eq!(clip(&view, cx, "added"), Some(on("picture", 15., 20.)));
    // The tracks allow no overlap.
    drag(cx, (50., 20.), (180., 20.));
    assert!(clip(&view, cx, "intro").is_some_and(|clip| clip.1 < 8.));
}

#[gpui::test]
fn the_arrows_follow_the_tracks(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, false);
    let active = |cx: &VisualTestContext| view.read_with(cx, |video, _| video.model.active());
    cx.update(|window, cx| {
        let focus = view.read(cx).model.focus_handle(cx);
        focus.focus(window, cx);
    });
    keys(cx, "down");
    assert_eq!(active(cx).as_deref(), Some("song"));
    keys(cx, "up right");
    assert_eq!(active(cx).as_deref(), Some("scene"));
    keys(cx, "space down right enter");
    assert_eq!(clip(&view, cx, "scene"), Some(on("sound", 21., 31.)));
    // The view follows a clip that leaves it.
    keys(cx, "space");
    for _ in 0..20 {
        keys(cx, "right");
    }
    keys(cx, "enter");
    assert_eq!(clip(&view, cx, "scene"), Some(on("sound", 41., 51.)));
    assert!(offset(&view, cx) >= 110.);
    assert_eq!(view.read_with(cx, |video, _| video.changes), 2);
}

#[gpui::test]
fn a_drag_at_the_end_of_the_view_goes_on_from_either_side(cx: &mut TestAppContext) {
    for rtl in [false, true] {
        let (view, cx) = open(cx, rtl);
        let side = |x: f32| if rtl { 400. - x } else { x };
        let intro = bounds(cx, "intro").center().x.as_f32();
        assert!((side(intro) - 50.).abs() < 0.5, "{rtl} {intro}");
        press(cx, point(px(side(250.)), px(20.)));
        let edge = point(px(side(398.)), px(20.));
        cx.simulate_mouse_move(edge, MouseButton::Left, Modifiers::default());
        for _ in 0..30 {
            cx.update(Window::simulate_next_frame);
            cx.run_until_parked();
        }
        release(cx, edge);
        let scene = bounds(cx, "scene").center().x.as_f32();
        assert!((side(scene) - 398.).abs() <= 25., "{rtl} {scene}");
        let start = clip(&view, cx, "scene").map_or(0., |clip| clip.1);
        assert!(start > 45., "{rtl} {start}");
    }
}
