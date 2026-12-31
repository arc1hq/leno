```rust
use gpui::{Context, Entity, Focusable, Window, div, prelude::*, px};
use leno_gpui_ui::{
    ButtonKind, Controls, Editor, Field, Input, InputEvent, Select,
    select::{Item, Model}, theme,
};
use leno_gpui::field::{self, Check, Form};

struct Invite {
    form: Form<&'static str, &'static str>,
    email: Entity<Editor>,
    role: Model,
    chosen: Option<gpui::SharedString>,
    sent: bool,
}

fn check_email(text: &str) -> Check<&'static str> {
    match text.trim() {
        "" => Check::Missing,
        text if text.contains('@') => Check::Ok,
        _ => Check::Bad("Enter an address with an @ sign."),
    }
}

impl Invite {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe_in(&email, window, |view, editor, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Change => {
                    let value = editor.read(cx).text().to_owned();
                    let check = check_email(&value);
                    view.form.on(&"email", field::Input::Edit { value, check });
                }
                InputEvent::Submit => view.submit(window, cx),
                InputEvent::Focus(_) => {}
            }
            cx.notify();
        }).detach();
        Self {
            form: Form::new()
                .with("email", field::Field::new("", Check::Missing))
                .with("role", field::Field::new("", Check::Missing)),
            email,
            role: Model::new("role", cx),
            chosen: None,
            sent: false,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let submit = self.form.submit();
        self.sent = submit.go;
        match submit.focus {
            Some("email") => self.email.focus_handle(cx).focus(window, cx),
            Some(_) => self.role.focus_handle(cx).focus(window, cx),
            None => {}
        }
        cx.notify();
    }

    fn error(&self, key: &'static str, missing: &'static str) -> &'static str {
        match self.form.get(&key).and_then(|field| field.shown()) {
            Some(field::Shown::Missing) => missing,
            Some(field::Shown::Bad(message)) => message,
            None => "",
        }
    }
}

impl Render for Invite {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = theme(false);
        let email = Input::new("email", "Email")
            .description("We send the invitation here.")
            .error(self.error("email", "Enter an email address."))
            .required(true)
            .build(style, &self.email, window, cx);
        let error = self.error("role", "Choose a role.");
        let options = [Item::new("viewer", "Viewer"), Item::new("editor", "Editor")];
        let role = Select::new(style, "Role").placeholder("Choose one").error(error).build(
            &self.role, &options, self.chosen.as_deref(),
            cx.listener(|view, key: &gpui::SharedString, _, cx| {
                view.chosen = Some(key.clone());
                let value = key.to_string();
                view.form.on(&"role", field::Input::Edit { value, check: Check::Ok });
                cx.notify();
            }), window, cx);
        div().flex().flex_col().items_start().gap(px(theme::SPACE.card))
            .child(email)
            .child(Field::new("role-field", "Role").error(error).required(true)
                .focus(self.role.focus_handle(cx))
                .build(style, role))
            .child(Controls::new(style).button(
                "send", if self.sent { "Sent" } else { "Send invitation" }, ButtonKind::Primary,
                cx.listener(|view, _, window, cx| view.submit(window, cx)),
            ))
    }
}
```
