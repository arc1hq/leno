#![cfg(test)]
//! TriggerMenu and TokenInput together.

use gpui::{
    Bounds, Context, Entity, Focusable, Modifiers, Pixels, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px,
};
use leno_gpui_ui::{
    TokenInput, TriggerMenu, theme,
    token_input::{Editor, Token},
    trigger_menu::{Event, Item, Model, Rule},
};

struct Page {
    editor: Entity<Editor>,
    menu: Entity<Model>,
    dark: bool,
    quiet: bool,
    disabled: bool,
    count: usize,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(self.dark).with_motion_scale(0.);
        let items: Vec<_> = (0..self.count)
            .map(|at| {
                Item::new(format!("p{at}"), format!("Person {at}"))
                    .description(format!("Team {at}"))
                    .icon(|| div().size(px(16.)))
                    .enabled(at != 1)
                    .group(at / 10)
            })
            .collect();
        let field = TokenInput::new("message", "Message")
            .rows(4)
            .icon(|token| (token.kind == "person").then(|| div().size_full().into_any_element()))
            .disabled(self.disabled)
            .build(t, &self.editor, window, cx);
        let menu = TriggerMenu::new("people", "People").groups(&["First", "Second"]);
        let menu = if self.quiet { menu.empty("") } else { menu };
        let menu = menu.build(t, &self.menu, &items, window, cx);
        div().p(px(20.)).w(px(300.)).child(field).child(menu)
    }
}

fn open(multiline: bool, cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    let (page, cx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| {
            if multiline {
                Editor::multiline("", window, cx)
            } else {
                Editor::new("", window, cx)
            }
        });
        let menu = cx.new(|cx| Model::new(&editor, [Rule::new("@")], window, cx));
        cx.subscribe_in(&menu, window, |_, menu, event: &Event, window, cx| {
            let token = Token::new("person", event.key.as_str(), "Ada Lovelace");
            menu.update(cx, |menu, cx| menu.insert(&event.found, token, window, cx));
        })
        .detach();
        editor.focus_handle(cx).focus(window, cx);
        Page {
            editor,
            menu,
            dark: false,
            quiet: false,
            disabled: false,
            count: 20,
        }
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (page, cx)
}

fn value(page: &Entity<Page>, cx: &mut VisualTestContext) -> String {
    page.read_with(cx, |page, cx| page.editor.read(cx).value().encode())
}

fn bounds(id: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(id).unwrap()
}

#[gpui::test]
fn a_mention_becomes_a_token_in_either_editor(cx: &mut TestAppContext) {
    for multiline in [false, true] {
        let (page, cx) = open(multiline, cx);
        cx.simulate_input("ask @");
        cx.simulate_keystrokes("down enter");
        cx.simulate_input("now");
        let token = "[@Ada Lovelace](person:p2)";
        assert_eq!(value(&page, cx), format!("ask {token} now"));
        cx.simulate_keystrokes("left left left backspace backspace");
        assert_eq!(value(&page, cx), "ask now");
        cx.simulate_keystrokes("secondary-z");
        assert_eq!(value(&page, cx), format!("ask {token}now"));
    }
}

#[gpui::test]
fn the_list_stays_in_the_window_and_scrolls(cx: &mut TestAppContext) {
    let (page, cx) = open(true, cx);
    cx.simulate_resize(gpui::size(px(300.), px(260.)));
    cx.simulate_input("@");
    let list = bounds("people:list", cx);
    assert!(
        list.right() <= px(300.) && list.bottom() <= px(260.),
        "{list:?}"
    );
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    let bottom = bounds("people:option:p19", cx);
    assert!(bottom.top() >= list.top() && bottom.bottom() <= list.bottom());
    cx.simulate_click(bottom.center(), Modifiers::default());
    assert_eq!(value(&page, cx), "[@Ada Lovelace](person:p19) ");
}

#[gpui::test]
fn a_list_without_matches_says_so_or_stays_away(cx: &mut TestAppContext) {
    let (page, cx) = open(true, cx);
    cx.simulate_input("@zzz");
    assert!(cx.debug_bounds("empty").is_some());
    page.update(cx, |page, cx| {
        page.quiet = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("people:list").is_none());
}

#[gpui::test]
fn a_disabled_field_shows_its_tokens_and_no_list(cx: &mut TestAppContext) {
    let (page, cx) = open(true, cx);
    cx.simulate_input("@");
    page.update(cx, |page, cx| {
        page.disabled = true;
        page.dark = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("people:list").is_none());
}
