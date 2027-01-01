#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, KeyUpEvent, Keystroke, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui_ui::{Pagination, pagination::Count, theme};

#[expect(clippy::struct_excessive_bools, reason = "each is one setting")]
struct List {
    page: usize,
    count: Count,
    asked: Vec<usize>,
    refuse: bool,
    short: bool,
    rtl: bool,
    disabled: bool,
}

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let go = cx.listener(|this, page: &usize, _, cx| {
            this.asked.push(*page);
            if !this.refuse {
                this.page = *page;
            }
            cx.notify();
        });
        let t = theme(false).with_motion_scale(0.);
        let pages = Pagination::new(t, "pages", "Invoices")
            .short(self.short)
            .rtl(self.rtl)
            .disabled(self.disabled)
            .build(self.page, self.count, go, window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(pages)
            .child(div().id("after").size(px(10.)).focusable().tab_stop(true))
    }
}

struct Page<'a> {
    view: Entity<List>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Page<'a> {
    fn new(cx: &'a mut TestAppContext, change: impl FnOnce(&mut List)) -> Self {
        let (view, cx) = cx.add_window_view(|window, _| {
            window.activate_window();
            let mut view = List {
                page: 5,
                count: Count::Known(20),
                asked: Vec::new(),
                refuse: false,
                short: false,
                rtl: false,
                disabled: false,
            };
            change(&mut view);
            view
        });
        cx.simulate_resize(size(px(800.), px(300.)));
        cx.run_until_parked();
        Self { view, cx }
    }

    fn set(&mut self, change: impl FnOnce(&mut List)) {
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

    fn click(&mut self, key: &'static str) {
        let at = self.rect(key).center();
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn tab(&mut self) {
        self.cx.update(Window::focus_next);
        self.cx.run_until_parked();
    }

    fn enter(&mut self) {
        self.cx.simulate_keystrokes("enter");
        let keystroke = Keystroke::parse("enter").unwrap();
        self.cx.simulate_event(KeyUpEvent { keystroke });
        self.cx.run_until_parked();
    }

    fn page(&self) -> usize {
        self.view.read_with(self.cx, |view, _| view.page)
    }

    fn asked(&self) -> Vec<usize> {
        self.view.read_with(self.cx, |view, _| view.asked.clone())
    }

    fn heard(&mut self) -> String {
        self.cx.simulate_accessibility_activation();
        let tree = self.cx.update(|window, _| window.debug_a11y_tree_json());
        tree.unwrap_or_default()
    }
}

#[gpui::test]
fn numbers_and_turns_change_the_page(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    page.click("pages-page-6");
    page.click("pages-next");
    page.click("pages-previous");
    page.click("pages-page-20");
    assert_eq!(page.asked(), [6, 7, 6, 20]);
    page.click("pages-next");
    page.click("pages-page-20");
    assert_eq!(page.asked().len(), 4, "nothing follows the last page");
}

#[gpui::test]
fn nothing_moves_while_paging(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.page = 1);
    let (next, width) = (page.rect("pages-next"), page.rect("pages").size.width);
    for at in 2..=20 {
        page.click("pages-next");
        assert_eq!(page.page(), at);
        assert_eq!(page.rect("pages-next"), next);
        assert_eq!(page.rect("pages").size.width, width);
    }
    page.set(|view| {
        view.page = 1;
        view.count = Count::Unknown { more: true };
    });
    let next = page.rect("pages-next");
    for _ in 0..8 {
        page.click("pages-next");
        assert_eq!(page.rect("pages-next"), next);
    }
    page.set(|view| view.count = Count::Unknown { more: false });
    page.click("pages-next");
    assert_eq!(page.page(), 9);
}

#[gpui::test]
fn the_keyboard_keeps_its_place(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.page = 18);
    page.cx.update(Window::focus_prev);
    page.cx.update(Window::focus_prev);
    page.cx.run_until_parked();
    page.enter();
    page.enter();
    assert_eq!(page.page(), 20);
    page.enter();
    assert_eq!(page.asked(), [19, 20], "Next keeps focus at the end");
    page.cx.update(Window::focus_prev);
    page.cx.update(Window::focus_prev);
    page.cx.run_until_parked();
    page.enter();
    assert_eq!(page.page(), 19);
    page.set(|view| {
        view.count = Count::Known(4);
        view.page = 3;
    });
    page.tab();
    page.enter();
    assert_eq!(page.page(), 4, "focus went to page 3, and Tab to 4");
}

#[gpui::test]
fn a_refused_page_changes_nothing(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.refuse = true);
    page.click("pages-page-6");
    assert_eq!((page.asked(), page.page()), (vec![6], 5));
    assert!(page.heard().contains("Current page"));
}

#[gpui::test]
fn every_control_has_a_name(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |_| {});
    let heard = page.heard();
    for part in [
        "\"Navigation\"",
        "Invoices",
        "Previous",
        "Page 4",
        "Page 20",
        "Current page",
        "Next",
    ] {
        assert!(heard.contains(part), "{part} {heard}");
    }
    page.set(|view| view.page = 1);
    assert!(page.heard().contains("Unavailable"));
}

#[gpui::test]
fn the_short_form_says_the_page_when_it_changes(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.short = true);
    assert!(page.cx.debug_bounds("pages-page-5").is_none());
    page.click("pages-next");
    let heard = page.heard();
    for part in ["Page 6 of 20", "\"Status\""] {
        assert!(heard.contains(part), "{part} {heard}");
    }
    page.set(|view| view.count = Count::Unknown { more: true });
    let heard = page.heard();
    assert!(heard.contains("Page 6") && !heard.contains("Page 6 of"));
}

#[gpui::test]
fn a_disabled_or_mirrored_row(cx: &mut TestAppContext) {
    let mut page = Page::new(cx, |view| view.rtl = true);
    assert!(page.rect("pages-previous").left() > page.rect("pages-next").left());
    assert!(page.rect("pages-page-1").left() > page.rect("pages-page-20").left());
    page.set(|view| view.disabled = true);
    page.click("pages-page-6");
    page.click("pages-next");
    page.tab();
    page.enter();
    assert_eq!(page.asked(), [0; 0]);
}
