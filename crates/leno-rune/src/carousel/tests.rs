use super::*;
use rune::{Env, KeyEvent, Mods, Runtime};

const WIDTH: f32 = 300.0;
const GAP: f32 = 20.0;
const FRAME: f64 = 1.0 / 60.0;
const MIDDLE: (f32, f32) = (150.0, 100.0);
/// Where the pointer rests outside the carousel.
const AWAY: (f32, f32) = (470.0, 470.0);

struct App {
    carousel: Carousel,
    options: Options,
    /// Keeps the page it has.
    refuses: bool,
    /// Keeps it without drawing again.
    silent: bool,
    turns: Vec<usize>,
    pressed: usize,
}

impl App {
    fn turn(&mut self, page: usize) {
        self.turns.push(page);
        if !self.refuses {
            self.options.page = page;
        }
    }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let shown = s
        .carousel
        .bind(s.options, cx, |s: &mut App, page, _| s.turn(page));
    let viewport = shown.viewport(col().w(WIDTH).h(200.0), |at| {
        button::button(
            col()
                .key(format!("open-{at}"))
                .label("Open")
                .w_full()
                .h_full(),
            |s: &mut App, _| s.pressed += 1,
        )
    });
    let item = |key: &str| row().key(key).label(key).size(20.0, 20.0);
    let region = col()
        .label("Photos")
        .child(viewport)
        .child(shown.previous(item("previous")))
        .child(shown.next(item("next")))
        .child(shown.play(item("play")))
        .child(shown.dots(row().label("Slides"), |_| row().size(8.0, 8.0)));
    col()
        .w_full()
        .h_full()
        .items_start()
        .child(shown.region(region))
        .child(button::button(item("outside"), |_: &mut App, _| {}))
}

fn runtime(pages: Pages, page: usize, change: impl FnOnce(&mut Options)) -> Runtime<App> {
    let mut options = Options {
        gap: GAP,
        settle: 0.0,
        ..Options::new(pages, page)
    };
    change(&mut options);
    let app = App {
        carousel: Carousel::new("photos"),
        options,
        refuses: false,
        silent: false,
        turns: Vec::new(),
        pressed: 0,
    };
    let mut rt = Runtime::new(app, view, (480.0, 480.0), Env::default());
    rt.poll = Some(|s, _, tx| {
        let page = s.carousel.poll(tx);
        if let Some(page) = page {
            s.turn(page);
        }
        page.is_some() && !s.silent
    });
    rt.window_focus(true);
    rt.pointer_move(AWAY.0, AWAY.1);
    settle(&mut rt);
    rt
}

fn plain(slides: usize) -> Runtime<App> {
    runtime(Pages::new(slides), 0, |_| {})
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..4 {
        rt.frame(FRAME);
    }
}

fn wait(rt: &mut Runtime<App>, seconds: f64) {
    let mut left = seconds;
    while left > 0.0 {
        rt.frame(left.min(0.1));
        left -= 0.1;
    }
}

fn press(rt: &mut Runtime<App>, keys: &[Key]) {
    for key in keys {
        rt.key(KeyEvent::from(key.clone()));
        settle(rt);
    }
}

fn rect(rt: &Runtime<App>, slide: usize) -> [f32; 4] {
    rt.presented(&format!("open-{slide}")).unwrap().0
}

fn drag(rt: &mut Runtime<App>, dx: f32, dy: f32) {
    let (x, y) = MIDDLE;
    rt.pointer_down(x, y);
    for part in [0.25, 0.5, 1.0] {
        wait(rt, 0.3);
        rt.pointer_move(x + dx * part, y + dy * part);
        settle(rt);
    }
    wait(rt, 0.3);
}

fn swipe(rt: &mut Runtime<App>, dx: f32, dy: f32) {
    drag(rt, dx, dy);
    rt.pointer_up(MIDDLE.0 + dx, MIDDLE.1 + dy);
    settle(rt);
}

fn scroll(rt: &mut Runtime<App>, dx: f32, dy: f32, phase: GesturePhase) {
    let event = WheelEvent::new(dx, dy).at(MIDDLE.0, MIDDLE.1);
    rt.wheel_event(event.phase(phase).precise(true));
    rt.frame(FRAME);
}

fn node(rt: &mut Runtime<App>, key: &str) -> rune::rune_a11y::Node {
    let tree = rt.accessibility_tree();
    let found = tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key));
    found.unwrap().1.clone()
}

#[test]
fn slides_fill_the_viewport_with_a_gap_between() {
    let rt = runtime(Pages::new(5).view(2), 0, |_| {});
    assert_eq!(rect(&rt, 0), [0.0, 0.0, 140.0, 200.0]);
    assert_eq!(rect(&rt, 1), [160.0, 0.0, 140.0, 200.0]);
}

#[test]
fn buttons_turn_pages_and_end_at_the_last() {
    let mut rt = plain(3);
    press(&mut rt, &[Key::Tab, Key::Tab, Key::Tab]);
    assert_eq!(rt.presented_focus_key(), Some("next"));
    press(&mut rt, &[Key::Enter]);
    assert_eq!(rt.state.turns, [1]);
    assert_eq!(rect(&rt, 1)[0], 0.0);
    press(&mut rt, &[Key::Enter, Key::Enter]);
    assert_eq!(rt.state.turns, [1, 2], "no page after the last");
    assert_eq!(rt.presented_focus_key(), Some("next"), "it keeps its focus");
}

#[test]
fn tab_reaches_only_the_slides_in_view() {
    let mut rt = runtime(Pages::new(5).view(2), 1, |_| {});
    let mut seen = Vec::new();
    for _ in 0..3 {
        press(&mut rt, &[Key::Tab]);
        seen.push(rt.presented_focus_key().unwrap().to_owned());
    }
    assert_eq!(seen, ["open-2", "open-3", "previous"]);
}

#[test]
fn focus_in_a_slide_that_leaves_moves_to_the_new_one() {
    let mut rt = plain(5);
    press(&mut rt, &[Key::Tab]);
    assert_eq!(rt.presented_focus_key(), Some("open-0"));
    press(&mut rt, &[Key::Right]);
    assert_eq!(rt.presented_focus_key(), Some("photos-slide-1"));
    press(&mut rt, &[Key::End]);
    assert_eq!(rt.presented_focus_key(), Some("photos-slide-4"));
    press(&mut rt, &[Key::Tab]);
    assert_eq!(rt.presented_focus_key(), Some("open-4"));
    rt.key(KeyEvent {
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
        key: Key::Tab,
    });
    settle(&mut rt);
    assert_ne!(
        rt.presented_focus_key(),
        Some("photos-slide-4"),
        "it is no Tab stop"
    );
}

#[test]
fn removed_slides_take_neither_the_page_nor_the_focus_along() {
    let mut rt = runtime(Pages::new(5), 4, |_| {});
    press(&mut rt, &[Key::Tab]);
    assert_eq!(rt.presented_focus_key(), Some("open-4"));
    rt.update(|s, _| s.options.pages = Pages::new(3));
    settle(&mut rt);
    assert_eq!(rt.presented_focus_key(), Some("photos-slide-2"));
    assert_eq!(rect(&rt, 2)[0], 0.0);
}

#[test]
fn the_dots_are_one_tab_stop_with_arrows() {
    let mut rt = plain(3);
    press(&mut rt, &[const { Key::Tab }; 5]);
    assert_eq!(rt.presented_focus_key(), Some("photos-dot-0"));
    press(&mut rt, &[Key::Right]);
    assert_eq!(rt.state.turns, [1]);
    press(&mut rt, &[Key::Right, Key::Right]);
    assert_eq!(rt.state.turns, [1, 2, 0], "the dots go around");
    press(&mut rt, &[Key::Tab]);
    assert_eq!(rt.presented_focus_key(), Some("outside"));
}

#[test]
fn a_drag_settles_on_the_nearest_page() {
    let mut rt = plain(3);
    swipe(&mut rt, -100.0, 0.0);
    assert_eq!(rt.state.turns, [0; 0]);
    assert_eq!(rect(&rt, 0)[0], 0.0);
    swipe(&mut rt, -200.0, 0.0);
    assert_eq!(rt.state.turns, [1]);
    assert_eq!(rect(&rt, 1)[0], 0.0);
}

#[test]
fn a_drag_moves_the_slides_and_presses_nothing_in_them() {
    let mut rt = plain(3);
    drag(&mut rt, -60.0, 0.0);
    assert_eq!(rect(&rt, 0)[0], -60.0);
    assert_eq!(rect(&rt, 1)[0], WIDTH + GAP - 60.0);
    rt.pointer_up(MIDDLE.0 - 60.0, MIDDLE.1);
    settle(&mut rt);
    assert_eq!(rt.state.pressed, 0);
    rt.pointer_down(MIDDLE.0, MIDDLE.1);
    rt.pointer_up(MIDDLE.0, MIDDLE.1);
    settle(&mut rt);
    assert_eq!(rt.state.pressed, 1, "a press without a drag still counts");
}

#[test]
fn escape_puts_a_drag_back() {
    let mut rt = plain(3);
    drag(&mut rt, -250.0, 0.0);
    press(&mut rt, &[Key::Escape]);
    assert_eq!(rect(&rt, 0)[0], 0.0);
    rt.pointer_up(0.0, 100.0);
    settle(&mut rt);
    assert_eq!(rt.state.turns, [0; 0]);
}

#[test]
fn a_refused_page_moves_back() {
    let mut rt = plain(3);
    rt.update(|s, _| s.refuses = true);
    swipe(&mut rt, -200.0, 0.0);
    press(&mut rt, &[Key::Right]);
    assert_eq!(rt.state.turns, [1, 1]);
    assert_eq!(rect(&rt, 0)[0], 0.0);
    assert_eq!(rt.presented_focus_key(), Some("open-0"));
}

#[test]
fn a_trackpad_turns_one_page_and_leaves_scrolling_across_alone() {
    let mut rt = plain(5);
    scroll(&mut rt, -10.0, 0.0, GesturePhase::Began);
    scroll(&mut rt, -60.0, 0.0, GesturePhase::Moved);
    scroll(&mut rt, 0.0, 0.0, GesturePhase::Ended);
    scroll(&mut rt, -90.0, 0.0, GesturePhase::Moved);
    settle(&mut rt);
    assert_eq!(rt.state.turns, [1]);
    scroll(&mut rt, 0.0, -50.0, GesturePhase::Began);
    scroll(&mut rt, -200.0, 0.0, GesturePhase::Moved);
    scroll(&mut rt, 0.0, 0.0, GesturePhase::Ended);
    settle(&mut rt);
    assert_eq!(rt.state.turns, [1]);
}

#[test]
fn a_trackpad_that_never_ends_settles() {
    let mut rt = plain(5);
    scroll(&mut rt, -200.0, 0.0, GesturePhase::Began);
    assert_eq!(rt.state.turns, [0; 0]);
    wait(&mut rt, 1.0);
    assert_eq!(rt.state.turns, [1]);
    assert_eq!(rect(&rt, 1)[0], 0.0);
}

#[test]
fn right_to_left_mirrors_slides_keys_and_drags() {
    let mut rt = runtime(Pages::new(5).view(2), 0, |options| options.rtl = true);
    assert_eq!(rect(&rt, 0)[0], 160.0);
    assert_eq!(rect(&rt, 1)[0], 0.0);
    press(&mut rt, &[Key::Tab, Key::Left]);
    assert_eq!(rt.state.turns, [1]);
    press(&mut rt, &[Key::Right]);
    assert_eq!(rt.state.turns, [1, 0]);
    swipe(&mut rt, 250.0, 0.0);
    assert_eq!(rt.state.turns, [1, 0, 1]);
    assert_eq!(rect(&rt, 2)[0], 160.0);
}

#[test]
fn vertical_slides_stack() {
    let vertical = |options: &mut Options| options.orientation = Orientation::Vertical;
    let mut rt = runtime(Pages::new(3), 0, vertical);
    assert_eq!(rect(&rt, 0), [0.0, 0.0, WIDTH, 200.0]);
    press(&mut rt, &[Key::Tab, Key::Right]);
    assert_eq!(rt.state.turns, [0; 0]);
    press(&mut rt, &[Key::Down]);
    assert_eq!(rt.state.turns, [1]);
    assert_eq!(rect(&rt, 1)[1], 0.0);
    swipe(&mut rt, 0.0, -150.0);
    assert_eq!(rt.state.turns, [1, 2]);
}

#[test]
fn looping_goes_on_past_the_end() {
    let mut rt = runtime(Pages::new(2).looping(true), 1, |_| {});
    drag(&mut rt, -100.0, 0.0);
    assert_eq!(rect(&rt, 0)[0], WIDTH + GAP - 100.0);
    rt.pointer_up(50.0, 100.0);
    settle(&mut rt);
    press(&mut rt, &[Key::Tab, Key::Right]);
    assert_eq!(rt.state.turns, [0]);
}

#[test]
fn slides_glide_to_the_page_also_when_the_app_turns_it() {
    let mut rt = runtime(Pages::new(3), 0, |options| options.settle = 0.4);
    rt.update(|s, _| s.options.page = 1);
    for _ in 0..6 {
        rt.frame(FRAME);
    }
    let x = rect(&rt, 1)[0];
    assert!(x > 1.0 && x < WIDTH, "{x}");
    wait(&mut rt, 3.0);
    assert_eq!(rect(&rt, 1)[0], 0.0);
}

#[test]
fn less_motion_jumps_and_never_starts_autoplay() {
    let mut rt = runtime(Pages::new(3), 0, |_| {});
    rt.set_system_reduced_motion(true);
    rt.update(|s, _| {
        s.options.settle = 0.4;
        s.options.autoplay = Some(Duration::from_secs(5));
    });
    settle(&mut rt);
    assert!(!rt.state.carousel.is_playing());
    rt.update(|s, _| s.options.page = 1);
    settle(&mut rt);
    assert_eq!(rect(&rt, 1)[0], 0.0);
}

fn autoplay(options: &mut Options) {
    options.autoplay = Some(Duration::from_secs(5));
}

#[test]
fn autoplay_turns_pages_starts_over_and_stays_silent() {
    let mut rt = runtime(Pages::new(3), 1, autoplay);
    wait(&mut rt, 4.5);
    assert_eq!(rt.state.turns, [0; 0]);
    wait(&mut rt, 1.0);
    assert_eq!(rt.state.turns, [2]);
    wait(&mut rt, 5.0);
    assert_eq!(rt.state.turns, [2, 0]);
    assert_eq!(rt.take_announcements().len(), 0);
}

#[test]
fn autoplay_goes_on_after_an_app_refuses_without_drawing() {
    let mut rt = runtime(Pages::new(3), 0, autoplay);
    rt.check_live_only(false);
    rt.update(|s, _| (s.refuses, s.silent) = (true, true));
    settle(&mut rt);
    wait(&mut rt, 5.5);
    assert_eq!(rt.state.turns, [1]);
    assert_eq!(rect(&rt, 0)[0], 0.0, "the slides move back");
    wait(&mut rt, 5.0);
    assert_eq!(rt.state.turns, [1, 1], "it asks for the same page again");
    rt.update(|s, _| (s.refuses, s.silent) = (false, false));
    wait(&mut rt, 5.0);
    assert_eq!(rt.state.turns, [1, 1, 1]);
    assert_eq!(rect(&rt, 1)[0], 0.0);
}

#[test]
fn autoplay_of_a_late_carousel_waits_its_full_time() {
    let mut rt = runtime(Pages::new(3), 0, |_| {});
    wait(&mut rt, 30.0);
    rt.update(|s, _| {
        s.carousel = Carousel::new("photos");
        autoplay(&mut s.options);
    });
    wait(&mut rt, 4.5);
    assert_eq!(rt.state.turns, [0; 0]);
    wait(&mut rt, 1.0);
    assert_eq!(rt.state.turns, [1]);
}

#[test]
fn a_window_in_the_background_makes_autoplay_wait() {
    let mut rt = runtime(Pages::new(3), 0, autoplay);
    wait(&mut rt, 3.0);
    rt.window_focus(false);
    wait(&mut rt, 20.0);
    assert_eq!(rt.state.turns, [0; 0]);
    rt.window_focus(true);
    wait(&mut rt, 2.5);
    assert_eq!(rt.state.turns, [1]);
}

#[test]
fn the_pointer_makes_autoplay_wait() {
    let mut rt = runtime(Pages::new(3), 0, autoplay);
    wait(&mut rt, 3.0);
    rt.pointer_move(50.0, 50.0);
    wait(&mut rt, 20.0);
    assert_eq!(rt.state.turns, [0; 0]);
    assert!(rt.state.carousel.is_playing());
    rt.pointer_move(AWAY.0, AWAY.1);
    wait(&mut rt, 2.5);
    assert_eq!(rt.state.turns, [1], "it had two seconds left");
}

#[test]
fn keyboard_focus_stops_autoplay_and_its_button_starts_it() {
    let mut rt = runtime(Pages::new(3), 0, autoplay);
    press(&mut rt, &[Key::Tab]);
    assert!(!rt.state.carousel.is_playing());
    wait(&mut rt, 20.0);
    assert_eq!(rt.state.turns, [0; 0]);
    press(&mut rt, &[Key::Tab, Key::Tab, Key::Tab]);
    assert_eq!(rt.presented_focus_key(), Some("play"));
    press(&mut rt, &[Key::Enter]);
    assert!(rt.state.carousel.is_playing());
    wait(&mut rt, 5.2);
    assert_eq!(rt.state.turns, [1]);
    press(&mut rt, &[Key::Enter]);
    assert!(!rt.state.carousel.is_playing());
}

#[test]
fn turning_a_page_stops_autoplay() {
    let mut rt = runtime(Pages::new(3), 0, autoplay);
    swipe(&mut rt, -200.0, 0.0);
    assert_eq!(rt.state.turns, [1]);
    assert!(!rt.state.carousel.is_playing());
}

#[test]
fn people_hear_the_slides_they_turn_to() {
    let mut rt = plain(3);
    let region = node(&mut rt, "photos");
    assert_eq!(region.label(), Some("Photos"));
    assert_eq!(region.role_description(), Some("carousel"));
    let slide = node(&mut rt, "photos-slide-0");
    assert_eq!(slide.label(), Some("1 of 3"));
    assert_eq!(slide.role_description(), Some("slide"));
    assert!(node(&mut rt, "previous").is_disabled());
    let dot = node(&mut rt, "photos-dot-0");
    assert_eq!(dot.label(), Some("Slide 1 of 3"));
    assert_eq!(dot.is_selected(), Some(true));
    swipe(&mut rt, -200.0, 0.0);
    let heard = rt.take_announcements();
    assert_eq!(heard, [("Slide 2 of 3".to_owned(), LiveRegion::Polite)]);
}
