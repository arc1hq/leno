use crate::support::{center, chord, close, focused, node, point, press, rect};
use leno_rune::overlay;
use leno_rune_ui::{ButtonKind, Controls, HoverCard, Theme, hover_card::Model, theme};
use rune::{Cx, El, Env, Key, Mods, Runtime, Side, col, rune_a11y::Role, text};

struct App {
    style: Theme,
    card: Model,
    side: Side,
    top: f32,
    shown: bool,
    disabled: bool,
    plain: bool,
    opened: usize,
}

fn card(s: &mut App) -> &mut Model {
    &mut s.card
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let ui = Controls::new(s.style);
    let link =
        |key: &'static str| ui.button(key, key, ButtonKind::Link, |s: &mut App, _| s.opened += 1);
    let person = |key: &'static str| {
        let content = if s.plain {
            text("About")
        } else {
            link("profile")
        };
        HoverCard::new(s.style, key, "About them")
            .side(s.side)
            .disabled(s.disabled)
            .build(link(key), content, &s.card, card)
    };
    let mut page = col()
        .w_full()
        .h_full()
        .pt(s.top)
        .items_center()
        .gap(120.0)
        .child(link("before"));
    if s.shown {
        page = page.child(person("grace"));
    }
    overlay::root(page.child(person("ada")).child(link("after")))
}

fn sized(size: (f32, f32), setup: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        style: theme(false).with_motion_scale(0.0),
        card: Model::new("card"),
        side: Side::Bottom,
        top: 20.0,
        shown: true,
        disabled: false,
        plain: false,
        opened: 0,
    };
    setup(&mut app);
    let mut rt = Runtime::new(app, view, size, Env::default());
    rt.poll = Some(|s, _, tx| s.card.poll(tx));
    rt.frame(0.0);
    rt
}

fn build() -> Runtime<App> {
    sized((500.0, 600.0), |_| {})
}

fn rest(rt: &mut Runtime<App>, key: &str) {
    let at = center(rt, key);
    point(rt, at);
    wait(rt, 0.6);
}

fn wait(rt: &mut Runtime<App>, seconds: f64) {
    rt.frame(seconds);
    rt.frame(0.0);
    rt.frame(0.0);
}

#[test]
fn a_resting_pointer_opens_the_card_beside_its_trigger() {
    let mut rt = build();
    let at = center(&rt, "grace");
    point(&mut rt, at);
    wait(&mut rt, 0.5);
    assert!(!rt.state.card.is_open());
    wait(&mut rt, 0.15);
    assert!(rt.state.card.shows("grace"));
    let m = rt.state.style.metrics.hover_card;
    let (card, link) = (rect(&rt, "card"), rect(&rt, "grace"));
    assert!((card[2] - m.width).abs() < 0.01);
    assert!(close(card[1], link[1] + link[3] + m.gap));
    assert!(close(card[0] + card[2] / 2.0, link[0] + link[2] / 2.0));
    let panel = node(&rt, "card");
    assert_eq!(
        (panel.role(), panel.label()),
        (Role::Group, Some("About them"))
    );
    assert_eq!(rt.portal_warnings(), Vec::<String>::new());
}

#[test]
fn the_card_stays_open_on_the_way_to_it_and_over_it() {
    let mut rt = build();
    rest(&mut rt, "grace");
    let ([x, y, w, h], [_, top, _, _]) = (rect(&rt, "grace"), rect(&rt, "card"));
    point(&mut rt, (x + w / 2.0, y + h - 1.0));
    point(&mut rt, (x + w / 2.0 + 2.0, f32::midpoint(y + h, top)));
    wait(&mut rt, 0.2);
    let link = center(&rt, "profile");
    point(&mut rt, link);
    wait(&mut rt, 2.0);
    assert!(rt.state.card.is_open());
    rt.pointer_down(link.0, link.1);
    rt.pointer_up(link.0, link.1);
    rt.frame(0.0);
    assert_eq!(rt.state.opened, 1);
    assert!(rt.state.card.is_open(), "a press inside keeps it");
    point(&mut rt, (490.0, 590.0));
    wait(&mut rt, 0.2);
    assert!(rt.state.card.is_open());
    wait(&mut rt, 0.15);
    assert!(!rt.state.card.is_open());
    rt.frame(0.5);
    assert!(!rt.animating());
}

#[test]
fn passing_over_a_trigger_opens_nothing() {
    let mut rt = build();
    let at = center(&rt, "grace");
    point(&mut rt, at);
    wait(&mut rt, 0.3);
    point(&mut rt, (490.0, 590.0));
    wait(&mut rt, 2.0);
    assert!(!rt.state.card.is_open());
}

#[test]
fn keyboard_focus_opens_it_and_tab_reaches_its_links() {
    let mut rt = build();
    rt.update(|_, tx| tx.focus("before", true));
    rt.frame(0.0);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "grace");
    wait(&mut rt, 0.65);
    assert!(rt.state.card.shows("grace"));
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "profile");
    wait(&mut rt, 1.0);
    assert!(rt.state.card.is_open(), "focus inside holds it open");
    press(&mut rt, Key::Escape);
    rt.frame(0.0);
    assert!(!rt.state.card.is_open());
    assert_eq!(focused(&rt), "grace");
    wait(&mut rt, 2.0);
    assert!(
        !rt.state.card.is_open(),
        "it waits for focus to arrive again"
    );
}

#[test]
fn shift_tab_returns_from_the_card_to_its_trigger() {
    let mut rt = build();
    rt.update(|_, tx| tx.focus("grace", true));
    rt.frame(0.0);
    wait(&mut rt, 0.65);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "profile");
    let back = Mods {
        shift: true,
        ..Mods::default()
    };
    chord(&mut rt, Key::Tab, back);
    assert_eq!(focused(&rt), "grace");
    wait(&mut rt, 1.0);
    assert!(rt.state.card.is_open());
    chord(&mut rt, Key::Tab, back);
    assert_eq!(focused(&rt), "before");
    wait(&mut rt, 0.35);
    assert!(!rt.state.card.is_open());
}

#[test]
fn tab_goes_past_a_card_that_holds_no_controls() {
    let mut rt = sized((500.0, 600.0), |s| s.plain = true);
    rt.update(|_, tx| tx.focus("grace", true));
    rt.frame(0.0);
    wait(&mut rt, 0.65);
    assert!(rt.state.card.is_open());
    press(&mut rt, Key::Tab);
    rt.frame(0.0);
    assert_eq!(focused(&rt), "ada");
}

#[test]
fn leaving_with_the_keyboard_closes_it() {
    let mut rt = build();
    rt.update(|_, tx| tx.focus("grace", true));
    rt.frame(0.0);
    wait(&mut rt, 0.65);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt), "ada");
    wait(&mut rt, 0.35);
    assert!(!rt.state.card.shows("grace"));
}

#[test]
fn escape_closes_a_hovered_card_until_the_pointer_returns() {
    let mut rt = build();
    rest(&mut rt, "grace");
    press(&mut rt, Key::Escape);
    let (x, y) = center(&rt, "grace");
    point(&mut rt, (x + 1.0, y));
    wait(&mut rt, 2.0);
    assert!(!rt.state.card.is_open());
    point(&mut rt, (490.0, 590.0));
    rest(&mut rt, "grace");
    assert!(rt.state.card.is_open());
}

#[test]
fn one_card_moves_between_triggers() {
    let mut rt = build();
    rest(&mut rt, "grace");
    rest(&mut rt, "ada");
    wait(&mut rt, 0.6);
    assert!(rt.state.card.shows("ada"));
    let (card, link) = (rect(&rt, "card"), rect(&rt, "ada"));
    assert!(card[1] >= link[1] + link[3]);
}

#[test]
fn the_card_flips_and_keeps_to_a_small_window() {
    let mut rt = sized((200.0, 460.0), |s| s.top = 60.0);
    rest(&mut rt, "ada");
    let card = rect(&rt, "card");
    assert!(card[0] >= -0.01 && card[0] + card[2] <= 200.01, "{card:?}");
    let mut rt = sized((500.0, 600.0), |s| s.side = Side::Top);
    rest(&mut rt, "ada");
    assert!(rect(&rt, "card")[1] < rect(&rt, "ada")[1]);
}

#[test]
fn a_trigger_that_leaves_takes_its_card_with_it() {
    let mut rt = build();
    rest(&mut rt, "grace");
    rt.update(|s, _| s.shown = false);
    rt.frame(0.0);
    assert!(!rt.state.card.is_open());
    rt.update(|s, _| s.shown = true);
    rt.frame(0.0);
    assert!(rt.presented("card").is_none());
    rest(&mut rt, "grace");
    assert!(rt.state.card.is_open());
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    wait(&mut rt, 1.0);
    assert!(!rt.state.card.is_open());
}

#[test]
fn it_fades_in_with_motion_and_jumps_without() {
    let mut rt = sized((500.0, 600.0), |s| s.style = theme(false));
    let at = center(&rt, "grace");
    point(&mut rt, at);
    rt.frame(0.59);
    rt.frame(0.02);
    rt.frame(0.02);
    let opacity = rt.presented("card").map_or(1.0, |(_, opacity)| opacity);
    assert!(opacity > 0.0 && opacity < 1.0, "{opacity}");
    let mut rt = build();
    let at = center(&rt, "grace");
    point(&mut rt, at);
    rt.frame(0.59);
    rt.frame(0.02);
    assert!(
        rt.presented("card")
            .is_some_and(|(_, opacity)| opacity > 0.99)
    );
}
