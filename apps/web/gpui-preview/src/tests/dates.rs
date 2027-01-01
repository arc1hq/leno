use super::{configure, enter};
use crate::{Gallery, samples};
use gpui::{ClipboardItem, Entity, Focusable, TestAppContext, VisualTestContext, px, size};
use leno_gpui_ui::calendar::Value;

type View = Entity<Gallery>;

/// The stage of these demos is taller than that of the others, most of all on a phone.
fn stage(width: f32) -> gpui::Size<gpui::Pixels> {
    size(px(width), px(if width < 600. { 480. } else { 408. }))
}

fn start<'a>(
    cx: &'a mut TestAppContext,
    slug: &str,
    width: f32,
) -> (View, &'a mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| Gallery::new(slug, window, cx));
    cx.simulate_resize(stage(width));
    cx.update(|window, _| window.activate_window());
    configure(&view, cx, slug, false);
    (view, cx)
}

fn fits(cx: &mut VisualTestContext, name: &'static str) {
    let bounds = cx.debug_bounds(name).unwrap();
    let stage = cx.update(|window, _| window.viewport_size());
    let inside = bounds.left() >= px(0.)
        && bounds.top() >= px(0.)
        && bounds.right() <= stage.width
        && bounds.bottom() <= stage.height;
    assert!(inside, "{name}: {bounds:?} in {stage:?}");
}

fn october(from: u8, to: u8) -> Value {
    samples::range(samples::day(10, from), samples::day(10, to))
}

#[gpui::test]
fn a_typed_trip_is_taken_or_explained(cx: &mut TestAppContext) {
    let (view, cx) = start(cx, "date-picker", 640.);
    let focus = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let handle = view.read(cx).dates.typed.focus_handle(cx);
            handle.focus(window, cx);
        });
        cx.run_until_parked();
    };
    focus(cx);
    cx.simulate_input("1019202610212026");
    cx.run_until_parked();
    let trip = |cx: &mut VisualTestContext| view.read_with(cx, |s, _| s.dates.trip.clone());
    assert_eq!(trip(cx), october(19, 21));
    focus(cx);
    cx.write_to_clipboard(ClipboardItem::new_string("Oct 27 – Oct 29, 2026".into()));
    cx.simulate_keystrokes("secondary-v");
    cx.run_until_parked();
    assert_eq!(trip(cx), october(27, 29));
    focus(cx);
    cx.simulate_keystrokes("alt-down");
    cx.run_until_parked();
    assert!(view.read_with(cx, |s, _| s.dates.typed.is_open()));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    focus(cx);
    cx.simulate_input("1002");
    cx.update(gpui::Window::blur);
    cx.run_until_parked();
    assert_eq!(trip(cx), Value::Range(None));
    assert!(cx.debug_bounds("trip-error").is_some());
}

#[gpui::test]
fn the_popups_fit_the_stage(cx: &mut TestAppContext) {
    let (view, cx) = start(cx, "date-picker", 640.);
    let [period, trip] = view.read_with(cx, |s, _| [s.dates.picker.clone(), s.dates.typed.clone()]);
    // Beside the presets, the calendar scrolls on a phone.
    for (width, picker, calendar) in [
        (640., &period, "period-calendar"),
        (640., &trip, "trip-calendar"),
        (343., &trip, "trip-calendar"),
        (264., &trip, "trip-calendar"),
    ] {
        cx.simulate_resize(stage(width));
        cx.update(|window, cx| picker.open(window, cx));
        cx.run_until_parked();
        cx.update(gpui::Window::simulate_next_frame);
        cx.run_until_parked();
        fits(cx, calendar);
        cx.update(|window, cx| picker.close(window, cx));
        cx.run_until_parked();
        cx.update(gpui::Window::simulate_next_frame);
        cx.run_until_parked();
    }
}

#[gpui::test]
fn the_calendar_shows_the_months_that_fit(cx: &mut TestAppContext) {
    let (view, cx) = start(cx, "calendar", 264.);
    for (width, months) in [(264., 1), (343., 1), (640., 2)] {
        cx.simulate_resize(stage(width));
        cx.run_until_parked();
        for _ in 0..2 {
            fits(cx, "stay");
            let wide = cx.debug_bounds("stay").unwrap().size.width;
            assert_eq!(wide > px(400.), months == 2, "{width}: {wide}");
            view.update(cx, |s, cx| {
                s.dates.week_numbers = !s.dates.week_numbers;
                cx.notify();
            });
            cx.run_until_parked();
        }
    }
}

#[gpui::test]
fn the_wheels_skip_noon(cx: &mut TestAppContext) {
    let (view, cx) = start(cx, "wheel-picker", 264.);
    let hour = view.read_with(cx, |s, _| s.dates.wheels[0].clone());
    cx.update(|window, cx| hour.focus_handle().focus(window, cx));
    for expected in [10, 0] {
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        assert_eq!(hour.selected(), Some(expected));
    }
    configure(&view, cx, "wheel-picker", true);
    assert!(hour.is_disabled());
}

#[gpui::test]
fn disabling_the_page_closes_the_calendar(cx: &mut TestAppContext) {
    let (view, cx) = start(cx, "date-picker", 640.);
    let picker = view.read_with(cx, |s, _| s.dates.picker.clone());
    cx.update(|window, cx| gpui::Focusable::focus_handle(&picker, cx).focus(window, cx));
    enter(cx);
    cx.run_until_parked();
    assert!(picker.is_open());
    configure(&view, cx, "date-picker", true);
    assert!(!picker.is_open());
}
