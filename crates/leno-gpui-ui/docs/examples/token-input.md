```rust
use gpui::{Context, Entity, Window, div, prelude::*};
use leno_gpui_ui::{
    TokenInput, TriggerMenu, theme,
    token_input::{Editor, InputEvent, Token, TokenText},
    trigger_menu::{Event, Item, Model, Rule},
};

const PEOPLE: [(&str, &str); 2] = [("1", "Ada Lovelace"), ("2", "Grace Hopper")];

struct Composer {
    editor: Entity<Editor>,
    people: Entity<Model>,
    sent: Vec<TokenText>,
}

impl Composer {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = Editor::multiline("", window, cx);
            editor.set_return_submits(true);
            editor
        });
        let people = cx.new(|cx| Model::new(&editor, [Rule::new("@")], window, cx));
        cx.subscribe_in(&people, window, |_, people, event: &Event, window, cx| {
            let Some((id, name)) = PEOPLE.iter().find(|(id, _)| *id == event.key) else {
                return;
            };
            let token = Token::new("person", *id, *name);
            people.update(cx, |menu, cx| menu.insert(&event.found, token, window, cx));
        }).detach();
        cx.subscribe_in(&editor, window, |view, editor, event: &InputEvent, window, cx| {
            if *event == InputEvent::Submit {
                view.sent.push(editor.read(cx).value());
                editor.update(cx, |editor, cx| editor.set_text("", window, cx));
            }
        }).detach();
        Self { editor, people, sent: Vec::new() }
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let people = PEOPLE.map(|(id, name)| Item::new(id, name));
        let field = TokenInput::new("message", "Message")
            .placeholder("Type @ to mention someone")
            .build(theme(false), &self.editor, window, cx);
        let menu = TriggerMenu::new("people", "People")
            .build(theme(false), &self.people, &people, window, cx);
        div().child(field).child(menu)
    }
}
```

`Editor::value` returns the text and its tokens. `encode` writes them as plain text to store, such as `Ask [@Ada Lovelace](person:1)`, and `TokenText::decode` reads that back for `set_value`. Use `Editor::new` for one line, and `icon` to draw a glyph for each kind of token.

`set_return_submits` lets Enter send the message. Shift+Enter still adds a line.
