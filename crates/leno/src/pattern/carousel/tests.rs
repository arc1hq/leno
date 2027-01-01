use super::{Autoplay, Pages, Track};
use crate::Ms;
use crate::behavior::auto_close::Hold;
use crate::behavior::roving::{Nav, Orientation};
use crate::behavior::swipe::{Input, Wheel};

const STEP: f32 = 300.0;

fn track(pages: Pages, page: usize) -> Track {
    let mut track = Track::new(pages, page, Orientation::Horizontal);
    track.measure(STEP);
    track.settle(0.4);
    track
}

/// Drags by `dx` over `span` and lets go. Returns the proposed page.
fn drag(track: &mut Track, dx: f32, start: Ms, span: u64) -> Option<usize> {
    track.drag(Input::Down { now: start }, start);
    for part in 1..=4_u16 {
        let now = start.after(Ms(span * u64::from(part) / 4));
        let dx = dx * f32::from(part) / 4.0;
        track.drag(Input::Move { dx, dy: 0.0, now }, now);
    }
    let now = start.after(Ms(span));
    track.drag(Input::Up { now }, now)
}

fn at(track: &Track, now: Ms, position: f32) {
    let found = track.position(now);
    assert!(
        (found - position).abs() < 0.01,
        "at {found}, not {position}"
    );
}

/// Frames until it rests. Returns when that was.
fn rest(track: &mut Track, mut now: Ms) -> Ms {
    for _ in 0..200 {
        if !track.tick(now) {
            return now;
        }
        now = now.after(Ms(16));
    }
    now
}

#[test]
fn slides_divide_into_pages_without_empty_places() {
    let pages = Pages::new(7).view(3);
    assert_eq!(pages.count(), 3);
    let shown = |page| pages.slides(page).collect::<Vec<_>>();
    assert_eq!(shown(0), [0, 1, 2]);
    assert_eq!(shown(1), [3, 4, 5]);
    assert_eq!(shown(2), [4, 5, 6]);
    assert!(pages.shows(2, 4) && !pages.shows(2, 3));
    assert_eq!([0, 3, 5, 6].map(|slide| pages.page_of(slide)), [0, 1, 1, 2]);
}

#[test]
fn looping_pages_wrap_their_slides() {
    let pages = Pages::new(5).view(2).looping(true);
    assert_eq!(pages.count(), 3);
    assert_eq!(pages.slides(2).collect::<Vec<_>>(), [4, 0]);
    assert_eq!(pages.to(2, Nav::Next), Some(0));
    assert_eq!(pages.to(0, Nav::Previous), Some(2));
}

#[test]
fn few_slides_make_one_page_that_goes_nowhere() {
    for slides in 0..=3 {
        let pages = Pages::new(slides).view(3).looping(true);
        assert_eq!(pages.count(), 1);
        assert_eq!(pages.lead(4), 0);
        assert_eq!(pages.slides(0).count(), slides);
        assert_eq!(pages.to(0, Nav::Next), None);
        let mut track = track(pages, 0);
        assert_eq!(drag(&mut track, -250.0, Ms(0), 400), None);
        at(&track, Ms(0), 0.0);
    }
}

#[test]
fn navigation_ends_at_the_ends_without_looping() {
    let pages = Pages::new(4);
    assert_eq!(pages.to(0, Nav::Previous), None);
    assert_eq!(pages.to(0, Nav::First), None);
    assert_eq!(pages.to(0, Nav::Next), Some(1));
    assert_eq!(pages.to(1, Nav::Last), Some(3));
    assert_eq!(pages.to(3, Nav::Next), None);
    assert_eq!(pages.to(3, Nav::First), Some(0));
}

#[test]
fn pages_are_described_by_the_slides_they_show() {
    assert_eq!(Pages::new(5).describe(1), "Slide 2 of 5");
    assert_eq!(Pages::new(4).view(2).describe(1), "Slides 3 and 4 of 4");
    assert_eq!(Pages::new(9).view(3).describe(1), "Slides 4 to 6 of 9");
    assert_eq!(Pages::new(0).describe(0), "No slides");
}

#[test]
fn a_page_of_slides_fills_the_viewport() {
    let pages = Pages::new(9).view(3);
    let length = pages.slide_length(320.0, 10.0);
    assert!((length - 100.0).abs() < f32::EPSILON);
    assert!(pages.slide_length(10.0, 10.0) >= 0.0);
}

#[test]
fn a_looping_slide_is_always_on_the_side_that_shows() {
    let pages = Pages::new(2).looping(true);
    let places = |position| [0, 1].map(|slide| pages.place(slide, position));
    assert_eq!(places(0.0), [0.0, 1.0]);
    assert_eq!(places(0.25), [-0.25, 0.75]);
    assert_eq!(places(1.25), [0.75, -0.25]);
    assert_eq!(places(-0.25), [0.25, -0.75]);
    assert_eq!(Pages::new(3).place(0, 2.0), -2.0, "not looping, it stays");
}

#[test]
fn quick_turns_add_up_and_settle_on_the_page() {
    let mut track = track(Pages::new(5), 0);
    assert_eq!(track.turn(Nav::Next, Ms(0)), Some(1));
    assert_eq!(track.turn(Nav::Next, Ms(50)), Some(2));
    track.follow(Pages::new(5), 2, Ms(50));
    assert!(track.tick(Ms(60)));
    assert!(track.position(Ms(200)) > 0.5);
    let now = rest(&mut track, Ms(60));
    assert!(now < Ms(1500), "settled after {now:?}");
    at(&track, now, 2.0);
}

#[test]
fn a_refused_page_springs_back() {
    let pages = Pages::new(5);
    let mut track = track(pages, 1);
    assert_eq!(track.turn(Nav::Next, Ms(0)), Some(2));
    track.follow(pages, 1, Ms(100));
    assert_eq!(track.page(), 1);
    let now = rest(&mut track, Ms(100));
    at(&track, now, 1.0);
}

#[test]
fn looping_goes_on_in_the_same_direction() {
    let pages = Pages::new(3).looping(true);
    let mut track = track(pages, 2);
    assert_eq!(track.turn(Nav::Next, Ms(0)), Some(0));
    track.follow(pages, 0, Ms(0));
    assert!(track.position(Ms(100)) > 2.0, "forward, not back over all");
    let now = rest(&mut track, Ms(0));
    at(&track, now, 0.0);

    track.follow(pages, 2, now);
    assert!(track.position(now.after(Ms(100))) < 0.0, "the short way");
}

#[test]
fn a_slow_drag_settles_on_the_nearest_page() {
    let mut track = track(Pages::new(5), 1);
    assert_eq!(drag(&mut track, -120.0, Ms(0), 2000), None);
    let now = rest(&mut track, Ms(2000));
    at(&track, now, 1.0);
    assert_eq!(drag(&mut track, -180.0, now, 2000), Some(2));
    let now = rest(&mut track, now.after(Ms(2000)));
    at(&track, now, 2.0);
}

#[test]
fn a_flick_turns_one_page_however_fast() {
    let mut track = track(Pages::new(9), 4);
    assert_eq!(drag(&mut track, -60.0, Ms(0), 60), Some(5));
    track.follow(Pages::new(9), 4, Ms(61));
    let now = rest(&mut track, Ms(61));
    assert_eq!(drag(&mut track, 290.0, now, 40), Some(3));
}

#[test]
fn a_flick_during_a_turn_keeps_the_page_it_was_going_to() {
    let pages = Pages::new(9);
    let mut track = track(pages, 0);
    track.turn(Nav::Next, Ms(0));
    track.follow(pages, 1, Ms(0));
    let caught = Ms(80);
    assert!(track.position(caught) < 0.9);
    assert_eq!(drag(&mut track, -30.0, caught, 40), None, "still page 1");
    assert_eq!(track.page(), 1);
}

#[test]
fn a_press_catches_it_and_letting_go_sends_it_on() {
    let pages = Pages::new(5);
    let mut track = track(pages, 0);
    track.turn(Nav::Next, Ms(0));
    track.follow(pages, 1, Ms(0));
    let (caught, later) = (Ms(150), Ms(900));
    let position = track.position(caught);
    track.drag(Input::Down { now: caught }, caught);
    at(&track, later, position);
    assert!(!track.tick(later), "nothing to animate while held");
    track.drag(Input::Up { now: later }, later);
    let now = rest(&mut track, later);
    at(&track, now, 1.0);
}

#[test]
fn the_ends_resist_a_drag() {
    let mut track = track(Pages::new(3), 0);
    track.drag(Input::Down { now: Ms(0) }, Ms(0));
    let now = Ms(500);
    track.drag(
        Input::Move {
            dx: 300.0,
            dy: 0.0,
            now,
        },
        now,
    );
    let position = track.position(now);
    assert!((-0.5..-0.1).contains(&position), "{position}");
    assert_eq!(track.drag(Input::Up { now }, now), None);
    let now = rest(&mut track, now);
    at(&track, now, 0.0);
}

#[test]
fn a_cancelled_drag_goes_back_where_it_was() {
    let mut track = track(Pages::new(3), 1);
    track.drag(Input::Down { now: Ms(0) }, Ms(0));
    let now = Ms(500);
    track.drag(
        Input::Move {
            dx: -280.0,
            dy: 0.0,
            now,
        },
        now,
    );
    assert!(track.taking());
    assert_eq!(track.drag(Input::Cancel, now), None);
    let now = rest(&mut track, now);
    at(&track, now, 1.0);
}

#[test]
fn right_to_left_turns_the_drag_around() {
    let mut track = track(Pages::new(3), 1);
    track.rtl(true);
    assert_eq!(drag(&mut track, 180.0, Ms(0), 2000), Some(2));
}

#[test]
fn vertical_slides_follow_a_vertical_drag() {
    let mut track = Track::new(Pages::new(3), 0, Orientation::Vertical);
    track.measure(STEP);
    let (start, now) = (Ms(0), Ms(900));
    track.drag(Input::Down { now: start }, start);
    track.drag(
        Input::Move {
            dx: 9.0,
            dy: -200.0,
            now,
        },
        now,
    );
    assert_eq!(track.drag(Input::Up { now }, now), Some(1));
    at(&track, now, 1.0);
}

#[test]
fn a_trackpad_turns_pages_and_leaves_scrolling_across_alone() {
    let pages = Pages::new(3);
    let mut track = track(pages, 0);
    let mut wheel = |dx: f32, dy: f32, phase: Wheel, now: Ms| {
        let page = track.drag(Input::Wheel { dx, dy, phase, now }, now);
        (track.taking(), page)
    };
    assert_eq!(wheel(-1.0, -9.0, Wheel::Began, Ms(0)), (false, None));
    assert_eq!(wheel(-50.0, 0.0, Wheel::Moved, Ms(20)), (false, None));
    assert_eq!(wheel(0.0, 0.0, Wheel::Ended, Ms(40)), (false, None));
    assert_eq!(wheel(-9.0, 1.0, Wheel::Began, Ms(100)), (true, None));
    assert_eq!(wheel(-50.0, 0.0, Wheel::Moved, Ms(140)), (true, None));
    assert_eq!(wheel(0.0, 0.0, Wheel::Ended, Ms(150)), (false, Some(1)));
    assert_eq!(
        wheel(-80.0, 0.0, Wheel::Moved, Ms(160)),
        (false, None),
        "momentum turns no further page"
    );
}

#[test]
fn a_trackpad_that_never_ends_settles_by_itself() {
    let mut track = track(Pages::new(3), 0);
    let now = Ms(0);
    let phase = Wheel::Began;
    track.drag(
        Input::Wheel {
            dx: -170.0,
            dy: 0.0,
            phase,
            now,
        },
        now,
    );
    let now = track.wake_at().unwrap_or_default();
    assert!(now > Ms(0));
    assert_eq!(track.drag(Input::Wake { now }, now), Some(1));
}

#[test]
fn no_settle_time_jumps() {
    let mut track = track(Pages::new(3), 0);
    track.settle(0.0);
    assert_eq!(track.turn(Nav::Last, Ms(0)), Some(2));
    assert!(!track.tick(Ms(0)));
    at(&track, Ms(0), 2.0);
}

#[test]
fn removed_slides_leave_it_on_a_page_that_exists() {
    let mut track = track(Pages::new(5), 4);
    track.drag(Input::Down { now: Ms(0) }, Ms(0));
    track.follow(Pages::new(3), 4, Ms(10));
    assert_eq!(track.page(), 2);
    at(&track, Ms(10), 2.0);
    assert_eq!(track.drag(Input::Up { now: Ms(20) }, Ms(20)), None);
}

#[test]
fn autoplay_waits_while_held_and_goes_on_with_the_time_left() {
    let mut autoplay = Autoplay::new(Ms(5000));
    assert!(!autoplay.is_playing());
    autoplay.play(Ms(0));
    autoplay.hold(Hold::Hover, true, Ms(3000));
    assert!(autoplay.is_playing(), "the button still says pause");
    assert_eq!(autoplay.wake_at(), None);
    autoplay.hold(Hold::Hover, false, Ms(9000));
    assert_eq!(autoplay.wake_at(), Some(Ms(11_000)));
    assert!(!autoplay.due(Ms(10_999)));
    assert!(autoplay.due(Ms(11_000)));
    assert_eq!(autoplay.wake_at(), Some(Ms(16_000)), "a full interval");
    autoplay.stop(Ms(12_000));
    assert!(!autoplay.is_playing());
    assert_eq!(autoplay.wake_at(), None);
}
