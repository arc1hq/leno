use std::time::Duration;

use leno_rune_ui::{
    Carousel,
    carousel::{Model, Pages},
    theme,
};
use rune::{Cx, El, Env, Key, Runtime, col};

const WIDTH: f32 = 400.0;
const SLIDE: f32 = 120.0;
const EVERY: Duration = Duration::from_secs(5);

struct App {
    model: Model,
    pages: Pages,
    page: usize,
    motion: f32,
    vertical: bool,
    rtl: bool,
    autoplay: Option<Duration>,
    dots: bool,
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let style = theme(false).with_motion_scale(s.motion);
    let mut carousel = Carousel::new(style, "Photos", s.pages, s.page)
        .rtl(s.rtl)
        .dots(s.dots);
    if s.vertical {
        carousel = carousel.vertical(SLIDE);
    }
    if let Some(every) = s.autoplay {
        carousel = carousel.autoplay(every);
    }
    let slide = |at| col().key(format!("slide-{at}")).w_full().h(SLIDE);
    let carousel = carousel.build(&s.model, cx, slide, |s: &mut App, page, _| s.page = page);
    col().items_start().child(col().w(WIDTH).child(carousel))
}

fn runtime(pages: Pages, change: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        model: Model::new("photos"),
        pages,
        page: 0,
        motion: 0.0,
        vertical: false,
        rtl: false,
        autoplay: None,
        dots: true,
    };
    change(&mut app);
    let mut rt = Runtime::new(app, view, (480.0, 480.0), Env::default());
    rt.poll = Some(|s, _, tx| {
        let page = s.model.poll(tx);
        s.page = page.unwrap_or(s.page);
        page.is_some()
    });
    rt.window_focus(true);
    rt.pointer_move(470.0, 470.0);
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<App>) {
    for _ in 0..3 {
        rt.frame(0.0);
    }
}

fn rect(rt: &Runtime<App>, key: &str) -> [f32; 4] {
    let presented = rt.presented(key);
    assert!(presented.is_some(), "{key} is missing");
    presented.unwrap_or_default().0
}

fn click(rt: &mut Runtime<App>, key: &str) {
    rt.click(key);
    settle(rt);
}

/// Which elements of a role there are, by name.
fn names(rt: &Runtime<App>, role: rune::rune_a11y::Role) -> Vec<String> {
    let tree = rt.accessibility_tree();
    let nodes = tree.nodes.iter().filter(|(_, node)| node.role() == role);
    nodes
        .filter_map(|(_, node)| node.label().map(ToOwned::to_owned))
        .collect()
}

#[test]
fn buttons_sit_beside_the_slides_and_turn_pages() {
    let mut rt = runtime(Pages::new(5).view(2), |_| {});
    let control = theme(false).control().height;
    let [x, _, width, height] = rect(&rt, "photos-previous");
    assert_eq!([x, width, height], [0.0, control, control]);
    let [x, _, width, _] = rect(&rt, "photos-next");
    assert_eq!(x + width, WIDTH);
    let [left, _, width, _] = rect(&rt, "photos-view");
    assert_eq!(
        [left, width],
        [control + 12.0, WIDTH - 2.0 * (control + 12.0)]
    );

    click(&mut rt, "photos-next");
    assert_eq!(rt.state.page, 1);
    assert_eq!(rect(&rt, "slide-2")[0], left, "no motion");
    let [_, y, _, height] = rect(&rt, "photos-view");
    assert_eq!([y, height], [0.0, SLIDE]);
    assert_eq!(rect(&rt, "slide-2")[1], y);
    assert!(rect(&rt, "photos-dots")[1] > height);
    click(&mut rt, "photos-previous");
    click(&mut rt, "photos-previous");
    assert_eq!(rt.state.page, 0);
}

#[test]
fn right_to_left_swaps_the_buttons() {
    let mut rt = runtime(Pages::new(3), |s| s.rtl = true);
    assert!(rect(&rt, "photos-previous")[0] > rect(&rt, "photos-next")[0]);
    click(&mut rt, "photos-next");
    assert_eq!(rt.state.page, 1);
}

#[test]
fn stacked_slides_have_the_height_they_are_given() {
    let mut rt = runtime(Pages::new(3), |s| s.vertical = true);
    let [_, y, _, height] = rect(&rt, "photos-view");
    assert_eq!(height, SLIDE);
    assert!(rect(&rt, "photos-previous")[1] < y);
    assert!(rect(&rt, "photos-next")[1] >= y + height);
    click(&mut rt, "photos-next");
    assert_eq!(rect(&rt, "slide-1")[1], y);
}

#[test]
fn each_page_has_a_dot_with_its_name() {
    use rune::rune_a11y::Role;
    let mut rt = runtime(Pages::new(5).view(2), |_| {});
    let dots = [
        "Slides 1 and 2 of 5",
        "Slides 3 and 4 of 5",
        "Slides 4 and 5 of 5",
    ];
    assert_eq!(names(&rt, Role::Tab), dots);
    assert_eq!(names(&rt, Role::Button), ["Previous slide", "Next slide"]);
    click(&mut rt, "photos-dot-2");
    assert_eq!(rt.state.page, 2);
    rt.update(|s, _| s.dots = false);
    settle(&mut rt);
    assert_eq!(names(&rt, Role::Tab), [""; 0]);
}

#[test]
fn one_page_needs_no_controls() {
    use rune::rune_a11y::Role;
    let rt = runtime(Pages::new(2).view(2), |s| s.autoplay = Some(EVERY));
    assert_eq!(names(&rt, Role::Button), [""; 0]);
    assert_eq!(rect(&rt, "photos-view")[2], WIDTH);
}

#[test]
fn the_button_for_autoplay_says_what_it_does() {
    use rune::rune_a11y::Role;
    let mut rt = runtime(Pages::new(3), |s| s.autoplay = Some(EVERY));
    assert!(names(&rt, Role::Button).contains(&"Pause slides".into()));
    click(&mut rt, "photos-play");
    assert!(!rt.state.model.is_playing());
    assert!(names(&rt, Role::Button).contains(&"Play slides".into()));
}

#[test]
fn keys_turn_pages_from_the_buttons() {
    let mut rt = runtime(Pages::new(3), |_| {});
    rt.update(|_, tx| tx.focus("photos-next", true));
    settle(&mut rt);
    rt.key(Key::Right.into());
    settle(&mut rt);
    rt.key(Key::End.into());
    settle(&mut rt);
    assert_eq!(rt.state.page, 2);
    assert_eq!(rt.presented_focus_key(), Some("photos-next"));
}

#[test]
fn slides_glide_when_motion_is_on() {
    let mut rt = runtime(Pages::new(3), |s| s.motion = 1.0);
    let [start, ..] = rect(&rt, "slide-0");
    rt.click("photos-next");
    rt.frame(0.0);
    rt.frame(0.1);
    let [x, ..] = rect(&rt, "slide-0");
    assert!(x < start, "it moves");
    rt.frame(1.0);
    settle(&mut rt);
    assert_eq!(rect(&rt, "slide-1")[0], start);
}

#[test]
fn many_dots_stay_inside_a_narrow_carousel() {
    for autoplay in [None, Some(EVERY)] {
        let few = runtime(Pages::new(5), |s| s.autoplay = autoplay);
        let many = runtime(Pages::new(40), |s| s.autoplay = autoplay);
        let gap = |rt: &Runtime<App>| {
            let [_, y, _, height] = rect(rt, "photos-view");
            rect(rt, "photos-dot-0")[1] - y - height
        };
        assert!(gap(&many) >= gap(&few) - 4.0, "{}", gap(&many));
        for at in [0, 20, 39] {
            let [x, _, width, _] = rect(&many, &format!("photos-dot-{at}"));
            assert!(x >= 0.0 && x + width <= WIDTH, "{at} is at {x}");
        }
    }
}
