//! `TriggerMenu` and `TokenInput` together.

use leno_rune_ui::{
    Input as Field, InputEvent, Textarea, TokenInput, TriggerMenu, icons, theme,
    token_input::{self, Token},
    trigger_menu::{Input, Item, Model, Rule, rows},
};
use rune::{Cx, El, Env, Ime, Key, KeyEvent, Mods, Runtime, TextEdit, Tx, col, rune_a11y::Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Line,
    Lines,
    /// The fields without tokens.
    Input,
    Textarea,
}

struct App {
    kind: Kind,
    edit: TextEdit,
    menu: Model,
    count: usize,
    quiet: bool,
    disabled: bool,
    sent: Vec<String>,
}

fn names(count: usize) -> Vec<(String, String, String)> {
    (0..count)
        .map(|at| {
            let of = |word: &str| format!("{word} {at}");
            (format!("p{at}"), of("Person"), of("Team"))
        })
        .collect()
}

fn items(names: &[(String, String, String)]) -> Vec<Item<'_>> {
    names
        .iter()
        .enumerate()
        .map(|(at, (key, name, team))| {
            Item::new(key.as_str(), name)
                .description(team)
                .icon(&icons::CHECK)
                .enabled(at != 1)
                .group(at / 10)
        })
        .collect()
}

impl App {
    fn edit(&mut self) -> &mut TextEdit {
        &mut self.edit
    }

    fn menu(&mut self) -> &mut Model {
        &mut self.menu
    }

    fn on_menu(&mut self, input: Input<String>, tx: &mut Tx) {
        let names = names(self.count);
        let rows = rows(&items(&names));
        let Some(choice) = self.menu.on("people", input, &rows, tx) else {
            return;
        };
        if matches!(self.kind, Kind::Line | Kind::Lines) {
            let token = Token::new("person", choice.key.as_str(), "Ada Lovelace");
            self.menu.insert(&mut self.edit, &choice.found, token);
        } else {
            let text = format!("@{}", choice.key);
            self.menu
                .insert(&mut self.edit, &choice.found, text.as_str());
        }
    }

    fn on_field(&mut self, event: InputEvent, _: &mut Tx) {
        if event == InputEvent::Submit {
            self.sent.push(token_input::value(&self.edit).encode());
        }
    }
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = theme(false).with_motion_scale(0.0);
    let names = names(s.count);
    let items = items(&names);
    let menu = TriggerMenu::new("people", "People").groups(&["First", "Second"]);
    let menu = if s.quiet { menu.empty("") } else { menu };
    let bind = menu.field(&s.menu, &items, App::edit, App::menu, App::on_menu);
    let tokens = || {
        TokenInput::new("message", "Message")
            .icon(&|token| (token.kind == "person").then_some(&icons::CHECK))
            .disabled(s.disabled)
            .bind(&bind)
    };
    let field = match s.kind {
        Kind::Line => tokens().build(t, &s.edit, App::edit, App::on_field),
        Kind::Lines => {
            let field = tokens().rows(4).return_submits(true);
            field.build(t, &s.edit, App::edit, App::on_field)
        }
        Kind::Input => {
            let field = Field::new("message", "Message").bind(&bind);
            field.build(t, &s.edit, App::edit, App::on_field)
        }
        Kind::Textarea => {
            let field = Textarea::new("message", "Message").bind(&bind);
            field.build(t, &s.edit, App::edit, App::on_field)
        }
    };
    let caret = cx.caret("message");
    let list = menu.build(
        t,
        &s.menu,
        &items,
        ("message", caret),
        App::menu,
        App::on_menu,
    );
    let page = col().w_full().h_full().padding(20.0);
    leno_rune::overlay::root(page.child(field).child(list))
}

type Rt = Runtime<App>;

const ALL: [Kind; 4] = [Kind::Line, Kind::Lines, Kind::Input, Kind::Textarea];

fn open(kind: Kind) -> Rt {
    let edit = if matches!(kind, Kind::Line | Kind::Lines) {
        token_input::editor("")
    } else {
        TextEdit::new("")
    };
    let app = App {
        kind,
        edit,
        menu: Model::new([Rule::new("@")]),
        count: 20,
        quiet: false,
        disabled: false,
        sent: Vec::new(),
    };
    let mut rt = Runtime::new(app, view, (300.0, 260.0), Env::default());
    rt.frame(0.0);
    click(&mut rt, "message");
    rt
}

fn settle(rt: &mut Rt) {
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(1.0);
}

fn held(rt: &mut Rt, key: Key, mods: Mods) {
    let mut event = KeyEvent::from(key.clone());
    event.mods = mods;
    rt.key(event);
    settle(rt);
    rt.key_up(key.into());
}

fn key(rt: &mut Rt, key: Key) {
    held(rt, key, Mods::default());
}

fn typed(rt: &mut Rt, text: &str) {
    for c in text.chars() {
        key(rt, Key::Text(c.to_string()));
    }
}

#[expect(clippy::unwrap_used, reason = "a missing element fails the test")]
fn click(rt: &mut Rt, target: &str) {
    let (x, y) = rt.find(target).unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

#[expect(clippy::unwrap_used, reason = "a missing element fails the test")]
fn place(rt: &Rt, target: &str) -> [f32; 4] {
    rt.presented(target).unwrap().0
}

fn value(rt: &Rt) -> String {
    token_input::value(&rt.state.edit).encode()
}

fn is_drawn(rt: &Rt) -> bool {
    rt.presented("people-list").is_some()
}

#[test]
fn a_mention_goes_into_every_field() {
    for kind in ALL {
        let mut rt = open(kind);
        typed(&mut rt, "ask @");
        assert!(is_drawn(&rt), "{kind:?}");
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        typed(&mut rt, "now");
        let tokens = matches!(kind, Kind::Line | Kind::Lines);
        let name = if tokens {
            "[@Ada Lovelace](person:p2)"
        } else {
            "@p2"
        };
        assert_eq!(value(&rt), format!("ask {name} now"), "{kind:?}");
        assert!(!is_drawn(&rt) && rt.state.edit.focused, "{kind:?}");
        assert!(rt.state.sent.is_empty(), "{kind:?}");
    }
}

#[test]
fn a_token_goes_and_comes_back_as_one_piece() {
    for kind in [Kind::Line, Kind::Lines] {
        let mut rt = open(kind);
        typed(&mut rt, "ask @");
        key(&mut rt, Key::Enter);
        key(&mut rt, Key::Backspace);
        key(&mut rt, Key::Backspace);
        assert_eq!(value(&rt), "ask ", "{kind:?}");
        rt.state.edit.undo();
        assert!(value(&rt).contains("](person:p0)"), "{kind:?}");
    }
}

#[test]
fn return_sends_and_shift_return_adds_a_line() {
    let mut rt = open(Kind::Lines);
    typed(&mut rt, "one");
    let shift = Mods {
        shift: true,
        ..Mods::default()
    };
    held(&mut rt, Key::Enter, shift);
    typed(&mut rt, "@");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent.len(), 0);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.sent, ["one\n[@Ada Lovelace](person:p0) "]);
}

#[test]
fn the_list_stays_in_the_window_and_scrolls() {
    let mut rt = open(Kind::Lines);
    typed(&mut rt, "@");
    let [x, y, width, height] = place(&rt, "people-popup");
    assert!(x >= 0.0 && y >= 0.0 && x + width <= 300.0 && y + height <= 260.0);
    key(&mut rt, Key::Up);
    let [_, top, _, tall] = place(&rt, "people-option-p19");
    assert!(top >= y && top + tall <= y + height, "{top} {tall}");
    click(&mut rt, "people-option-p19");
    assert_eq!(value(&rt), "[@Ada Lovelace](person:p19) ");
}

#[test]
fn a_list_without_matches_says_so_or_stays_away() {
    let mut rt = open(Kind::Lines);
    typed(&mut rt, "@zzz");
    assert!(rt.presented("people-popup").is_some());
    rt.state.quiet = true;
    settle(&mut rt);
    assert!(rt.presented("people-popup").is_none());
}

#[test]
fn a_disabled_field_and_composing_open_no_list() {
    let mut rt = open(Kind::Lines);
    rt.ime(Ime::Preedit("@".into(), None, vec![]));
    settle(&mut rt);
    assert!(!is_drawn(&rt));
    rt.ime(Ime::Commit("@".into()));
    settle(&mut rt);
    assert!(is_drawn(&rt));
    rt.state.disabled = true;
    settle(&mut rt);
    settle(&mut rt);
    assert!(!is_drawn(&rt));
}

#[test]
fn assistive_technology_hears_the_option_and_the_token() {
    let mut rt = open(Kind::Lines);
    typed(&mut rt, "@");
    let node = |rt: &Rt, key: &str| {
        let mut nodes = rt.accessibility_tree().nodes.into_iter();
        nodes.find(|(_, node)| node.author_id() == Some(key))
    };
    let (Some((_, field)), Some((id, option))) =
        (node(&rt, "message"), node(&rt, "people-option-p0"))
    else {
        unreachable!("the field and the first option have nodes")
    };
    assert_eq!(field.label(), Some("Message"));
    assert_eq!(field.is_expanded(), Some(true));
    assert_eq!(field.active_descendant(), Some(id));
    assert_eq!(option.role(), Role::ListBoxOption);
    assert_eq!(option.label(), Some("Person 0"));
    assert_eq!(option.description(), Some("Team 0"));
    let list = node(&rt, "people-list");
    assert!(list.is_some_and(|(_, list)| list.label() == Some("People")));
    key(&mut rt, Key::Enter);
    let field = node(&rt, "message");
    let value = field.and_then(|(_, field)| field.value().map(str::to_owned));
    assert_eq!(value.as_deref(), Some("Ada Lovelace "));
}
