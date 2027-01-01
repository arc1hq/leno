use crate::support::{click, focused, node, press, rect};
use leno_rune_ui::{Pagination, pagination::Count, theme};
use rune::{
    Cx, Direction, El, Env, Key, Mods, Runtime, Tx, col,
    rune_a11y::{Live, Role},
};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct App {
    page: usize,
    count: Count,
    asked: Vec<usize>,
    refuse: bool,
    short: bool,
    rtl: bool,
    disabled: bool,
}

fn go(s: &mut App, page: usize, _: &mut Tx) {
    s.asked.push(page);
    if !s.refuse {
        s.page = page;
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let pages = Pagination::new(theme(false).with_motion_scale(0.0), "pages", "Invoices")
        .short(s.short)
        .disabled(s.disabled)
        .build(s.page, s.count, go);
    col()
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .w_full()
        .child(pages)
}

fn runtime(change: impl FnOnce(&mut App)) -> Runtime<App> {
    let mut app = App {
        page: 5,
        count: Count::Known(20),
        asked: Vec::new(),
        refuse: false,
        short: false,
        rtl: false,
        disabled: false,
    };
    change(&mut app);
    let mut rt = Runtime::new(app, view, (800.0, 300.0), Env::default());
    rt.frame(0.0);
    rt
}

#[test]
fn numbers_and_turns_change_the_page() {
    let mut rt = runtime(|_| {});
    for key in ["page-6", "next", "previous", "page-20"] {
        click(&mut rt, &format!("pages-{key}"));
    }
    assert_eq!(rt.state.asked, [6, 7, 6, 20]);
    click(&mut rt, "pages-next");
    click(&mut rt, "pages-page-20");
    assert_eq!(rt.state.asked.len(), 4, "nothing follows the last page");
}

#[test]
fn nothing_moves_while_paging() {
    let mut rt = runtime(|s| s.page = 1);
    let (next, width) = (rect(&rt, "pages-next"), rect(&rt, "pages")[2]);
    for at in 2..=20 {
        click(&mut rt, "pages-next");
        assert_eq!(rt.state.page, at);
        assert_eq!(
            rect(&rt, "pages-next").map(f32::round),
            next.map(f32::round)
        );
        assert!((rect(&rt, "pages")[2] - width).abs() < 0.1);
    }
    rt.update(|s, _| {
        s.page = 1;
        s.count = Count::Unknown { more: true };
    });
    rt.frame(0.0);
    let next = rect(&rt, "pages-next");
    for _ in 0..8 {
        click(&mut rt, "pages-next");
        assert_eq!(
            rect(&rt, "pages-next").map(f32::round),
            next.map(f32::round)
        );
    }
    rt.update(|s, _| s.count = Count::Unknown { more: false });
    rt.frame(0.0);
    click(&mut rt, "pages-next");
    assert_eq!(rt.state.page, 9);
}

#[test]
fn the_keyboard_keeps_its_place() {
    let mut rt = runtime(|s| s.page = 18);
    let back = Mods {
        shift: true,
        ..Mods::default()
    };
    crate::support::chord(&mut rt, Key::Tab, back);
    assert_eq!(focused(&rt), "pages-next");
    for _ in 0..3 {
        press(&mut rt, Key::Enter);
    }
    assert_eq!(rt.state.asked, [19, 20]);
    assert_eq!(focused(&rt), "pages-next", "it keeps focus at the end");
    crate::support::chord(&mut rt, Key::Tab, back);
    assert_eq!(focused(&rt), "pages-page-20");
    rt.update(|s, _| {
        s.page = 3;
        s.count = Count::Known(4);
    });
    rt.frame(0.0);
    assert!(focused(&rt).starts_with("pages-"), "{}", focused(&rt));
}

#[test]
fn a_refused_page_changes_nothing() {
    let mut rt = runtime(|s| s.refuse = true);
    click(&mut rt, "pages-page-6");
    assert_eq!((rt.state.asked.as_slice(), rt.state.page), (&[6][..], 5));
    assert!(node(&rt, "pages-page-5").aria_current().is_some());
    assert!(node(&rt, "pages-page-6").aria_current().is_none());
}

#[test]
fn every_control_has_a_name() {
    let mut rt = runtime(|_| {});
    let root = node(&rt, "pages");
    assert_eq!(
        (root.role(), root.label()),
        (Role::Navigation, Some("Invoices"))
    );
    for (key, name) in [
        ("previous", "Previous"),
        ("page-4", "Page 4"),
        ("page-20", "Page 20"),
        ("next", "Next"),
    ] {
        let control = node(&rt, &format!("pages-{key}"));
        assert_eq!(
            (control.role(), control.label()),
            (Role::Button, Some(name))
        );
    }
    rt.update(|s, _| s.page = 1);
    rt.frame(0.0);
    assert!(node(&rt, "pages-previous").is_disabled());
}

#[test]
fn the_short_form_says_the_page_when_it_changes() {
    let mut rt = runtime(|s| s.short = true);
    assert!(rt.presented("pages-page-5").is_none());
    click(&mut rt, "pages-next");
    let status = node(&rt, "pages-status");
    assert_eq!(status.role(), Role::Status);
    assert_eq!(status.label(), Some("Page 6 of 20"));
    assert_eq!(status.live(), Some(Live::Polite));
    rt.update(|s, _| s.count = Count::Unknown { more: true });
    rt.frame(0.0);
    assert_eq!(node(&rt, "pages-status").label(), Some("Page 6"));
}

#[test]
fn a_disabled_or_mirrored_row() {
    let mut rt = runtime(|s| s.rtl = true);
    assert!(rect(&rt, "pages-previous")[0] > rect(&rt, "pages-next")[0]);
    assert!(rect(&rt, "pages-page-1")[0] > rect(&rt, "pages-page-20")[0]);
    rt.update(|s, _| s.disabled = true);
    rt.frame(0.0);
    click(&mut rt, "pages-page-6");
    click(&mut rt, "pages-next");
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.asked, [0; 0]);
}
