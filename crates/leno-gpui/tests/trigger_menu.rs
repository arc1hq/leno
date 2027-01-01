#![cfg(test)]

use gpui::{
    Bounds, Context, Entity, EntityInputHandler, FocusHandle, Focusable, KeyDownEvent, Keystroke,
    Modifiers, Pixels, TestAppContext, VisualTestContext, Window, div, prelude::*, px, size,
};
use leno_gpui::{
    input::{Editor, Event as Edited, Input, Token},
    trigger_menu::{Boundary, Event, Face, Item, Popup, Row, Rule, TriggerMenu},
};

const ROW: Pixels = px(20.);
const COLUMN: Pixels = px(6.);

const PEOPLE: [(&str, &str); 4] = [
    ("ada", "Ada"),
    ("alan", "Alan"),
    ("barbara", "Barbara"),
    ("grace", "Grace"),
];

/// Ten columns and two rows, with room below for the list.
struct Chat {
    editor: Entity<Editor>,
    menu: Entity<TriggerMenu>,
    next: FocusHandle,
    people: Vec<(&'static str, &'static str)>,
    token: bool,
    refuse: bool,
    submits: usize,
    /// Keys that reached the element around the field.
    outside: Vec<String>,
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rule = self.menu.read(cx).active().map(|found| found.rule);
        let rows: Vec<Row<'_, String>> = match rule {
            Some(0) => self
                .people
                .iter()
                .map(|(key, label)| {
                    Row::Item(Item::new((*key).to_owned(), label).enabled(*key != "barbara"))
                })
                .collect(),
            Some(_) => vec![Row::Item(Item::new("clear".to_owned(), "Clear"))],
            None => Vec::new(),
        };
        TriggerMenu::sync(&self.menu, &rows, window, cx);
        let field = Input::new("chat", "Message")
            .build(&self.editor, window, cx)
            .text_size(px(10.))
            .line_height(ROW)
            .w(COLUMN * 10. + px(1.))
            .h(ROW * 2.);
        let wanted = size(px(120.), px(80.));
        let room = self.menu.read(cx).room(px(4.), wanted, window, cx);
        let popup = room.and_then(|room| {
            let popup = Popup {
                id: "people",
                name: "People",
                groups: &[],
                room,
                describe: &|key| format!("Writes @{key}").into(),
            };
            TriggerMenu::popup(
                &self.menu,
                popup,
                |row| match row {
                    Face::Option(choice) => div().h(ROW).child(choice.label.to_owned()),
                    Face::Heading(_) | Face::Separator => div(),
                },
                |base, view| base.w(room.width).child(view).into_any_element(),
                window,
                cx,
            )
        });
        div()
            .size_full()
            .p(px(40.))
            .on_key_down(cx.listener(|chat, event: &KeyDownEvent, _, _| {
                chat.outside.push(event.keystroke.key.clone());
            }))
            .child(field)
            .children(popup)
            .child(div().id("next").size(px(10.)).track_focus(&self.next))
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Chat>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let editor = cx.new(|cx| Editor::multiline("", window, cx));
        editor.focus_handle(cx).focus(window, cx);
        let rules = [Rule::new("@"), Rule::new("/").boundary(Boundary::Start)];
        let menu = cx.new(|cx| TriggerMenu::new(&editor, rules, window, cx));
        cx.subscribe_in(
            &menu,
            window,
            |chat: &mut Chat, menu, event: &Event, window, cx| {
                if chat.refuse {
                    return;
                }
                menu.update(cx, |menu, cx| {
                    if chat.token {
                        let token = Token::new("person", event.key.as_str(), event.key.as_str());
                        menu.insert(&event.found, token, window, cx);
                    } else {
                        let text = format!("@{}", event.key);
                        menu.insert(&event.found, text.as_str(), window, cx);
                    }
                });
            },
        )
        .detach();
        cx.subscribe(&editor, |chat: &mut Chat, _, event: &Edited, _| {
            chat.submits += usize::from(*event == Edited::Submit);
        })
        .detach();
        Chat {
            editor,
            menu,
            next: cx.focus_handle().tab_stop(true),
            people: PEOPLE.to_vec(),
            token: false,
            refuse: false,
            submits: 0,
            outside: Vec::new(),
        }
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn text(view: &Entity<Chat>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |chat, cx| chat.editor.read(cx).text().to_owned())
}

fn lit(view: &Entity<Chat>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |chat, cx| {
        chat.menu.read(cx).highlight().map(str::to_owned)
    })
}

fn is_open(view: &Entity<Chat>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |chat, cx| chat.menu.read(cx).is_open())
}

fn list(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds("people:list").unwrap()
}

fn field(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds("chat").unwrap()
}

#[gpui::test]
fn typing_opens_the_list_at_the_trigger_and_enter_inserts(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("hi @");
    assert_eq!(lit(&view, cx).as_deref(), Some("ada"));
    let at = list(cx).origin - field(cx).origin;
    assert_eq!((at.x, at.y), (COLUMN * 3., ROW + px(4.)));
    cx.simulate_input("al");
    assert_eq!(lit(&view, cx).as_deref(), Some("alan"));
    assert_eq!(list(cx).left() - field(cx).left(), COLUMN * 3.);
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx), "hi @alan ");
    assert!(!is_open(&view, cx));
    assert!(cx.debug_bounds("people:list").is_none());
    // One step takes back the choice, and does not open the list again.
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&view, cx), "hi @al");
    assert!(!is_open(&view, cx));
}

#[gpui::test]
fn the_list_follows_text_that_wraps_and_scrolls(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("longer one @a");
    let at = list(cx).origin - field(cx).origin;
    // "one @a" moved to the second row as the list opened.
    assert_eq!((at.x, at.y), (COLUMN * 4., ROW * 2. + px(4.)));
    cx.simulate_keystrokes("enter enter enter");
    cx.simulate_input("@");
    let at = list(cx).origin - field(cx).origin;
    assert_eq!((at.x, at.y), (px(0.), ROW * 2. + px(4.)));
    assert!(is_open(&view, cx));
}

#[gpui::test]
fn the_list_takes_keys_only_while_an_option_is_lit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("@");
    cx.simulate_keystrokes("down down");
    // The disabled option is passed over.
    assert_eq!(lit(&view, cx).as_deref(), Some("grace"));
    cx.simulate_keystrokes("down up");
    assert_eq!(lit(&view, cx).as_deref(), Some("grace"));
    cx.simulate_keystrokes("tab");
    assert_eq!(text(&view, cx), "@grace ");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("@barbara");
    assert!(is_open(&view, cx));
    assert_eq!(lit(&view, cx), None);
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx), "@grace \n@barbara\n");
    let outside = view.read_with(cx, |chat, _| chat.outside.clone());
    assert!(!outside.contains(&"tab".to_owned()), "{outside:?}");
}

#[gpui::test]
fn escape_closes_it_once_and_a_shortcut_opens_it_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("@a");
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&view, cx));
    cx.simulate_input("l");
    assert!(!is_open(&view, cx));
    cx.simulate_keystrokes("ctrl-space");
    assert_eq!(lit(&view, cx).as_deref(), Some("alan"));
    cx.simulate_keystrokes("escape");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: Keystroke::parse("escape").unwrap(),
    });
    cx.simulate_keystrokes("escape");
    let outside = view.read_with(cx, |chat, _| chat.outside.clone());
    assert_eq!(outside.iter().filter(|key| *key == "escape").count(), 1);
    assert_eq!(text(&view, cx), "@al");
}

#[gpui::test]
fn a_press_inserts_and_keeps_focus_in_the_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |chat, _| chat.token = true);
    cx.simulate_input("@");
    let option = cx.debug_bounds("people:option:alan").unwrap();
    cx.simulate_click(option.center(), Modifiers::default());
    cx.run_until_parked();
    let (value, focused) = view.update_in(cx, |chat, window, cx| {
        let focus = chat.editor.focus_handle(cx);
        (
            chat.editor.read(cx).value().encode(),
            focus.is_focused(window),
        )
    });
    assert_eq!(value, "[@alan](person:alan) ");
    assert!(focused);
    cx.simulate_input("@");
    let disabled = cx.debug_bounds("people:option:barbara").unwrap();
    cx.simulate_click(disabled.center(), Modifiers::default());
    assert!(is_open(&view, cx));
}

#[gpui::test]
fn a_refused_choice_leaves_the_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |chat, _| chat.refuse = true);
    cx.simulate_input("@a");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&view, cx), "@a");
    assert!(!is_open(&view, cx));
}

#[gpui::test]
fn rows_can_go_while_the_list_is_open(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("@");
    cx.simulate_keystrokes("down");
    view.update(cx, |chat, cx| {
        chat.people.remove(1);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(lit(&view, cx).as_deref(), Some("ada"));
}

#[gpui::test]
fn another_trigger_shows_its_own_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("/");
    assert_eq!(lit(&view, cx).as_deref(), Some("clear"));
    cx.simulate_keystrokes("backspace");
    assert!(!is_open(&view, cx));
    cx.simulate_input("so /");
    assert!(!is_open(&view, cx));
}

#[gpui::test]
fn it_stays_closed_while_composing_and_for_the_app(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let editor = view.read_with(cx, |chat, _| chat.editor.clone());
    editor.update_in(cx, |editor, window, cx| {
        editor.replace_and_mark_text_in_range(None, "@", Some(1..1), window, cx);
    });
    cx.run_until_parked();
    assert!(!is_open(&view, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.replace_text_in_range(None, "@", window, cx);
    });
    cx.run_until_parked();
    assert!(is_open(&view, cx));
    editor.update_in(cx, |editor, window, cx| editor.set_text("", window, cx));
    cx.run_until_parked();
    editor.update_in(cx, |editor, window, cx| {
        editor.replace(0..0, "@", window, cx);
    });
    cx.run_until_parked();
    assert!(!is_open(&view, cx));
}

#[gpui::test]
fn leaving_the_text_or_the_trigger_closes_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("x @a");
    cx.simulate_keystrokes("left left left");
    assert!(!is_open(&view, cx));
    cx.simulate_keystrokes("end backspace");
    assert!(is_open(&view, cx));
    view.update_in(cx, |chat, window, cx| chat.next.focus(window, cx));
    cx.run_until_parked();
    assert!(!is_open(&view, cx));
}

#[gpui::test]
fn a_held_enter_chooses_once(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("@a");
    for is_held in [false, true, true] {
        cx.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse("enter").unwrap(),
            is_held,
            prefer_character_input: false,
        });
    }
    assert_eq!(text(&view, cx), "@ada ");
}

#[gpui::test]
fn assistive_technology_hears_the_list_from_the_field(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    cx.simulate_accessibility_activation();
    let node = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        let tree = cx.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let tree: serde_json::Value = serde_json::from_str(&tree).unwrap();
        (
            tree["nodes"][tree["gpui_focus"].as_str().unwrap()].clone(),
            tree.to_string(),
        )
    };
    let (field, _) = node(cx);
    assert!(field.to_string().contains("MultilineTextInput"), "{field}");
    assert_eq!(field["aria"]["expanded"], false);
    cx.simulate_input("@al");
    let (field, tree) = node(cx);
    assert_eq!(field["aria"]["expanded"], true, "{field}");
    assert_eq!(field["aria"]["value"], "@al");
    assert!(
        tree.contains("People") && tree.contains("Writes @alan"),
        "{tree}"
    );
}
