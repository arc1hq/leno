Submitting shows each error and focuses the first invalid control. Editing a value clears its error.

```rust
use leno_rune::{field::{self, Check, Form, Shown}, overlay};
use leno_rune_ui::{
    ButtonKind, Controls, Field, Input, InputEvent,
    select::{Item, Model, Select, update},
    theme,
};
use rune::{El, TextEdit, Tx, col};

const ROLES: [&str; 2] = ["Viewer", "Editor"];

struct Invite {
    email: TextEdit,
    menu: Model,
    role: Option<usize>,
    form: Form<&'static str, &'static str>,
}

impl Default for Invite {
    fn default() -> Self {
        let form = Form::new()
            .with("email", field::Field::new("", Check::Missing))
            .with("role", field::Field::new("", Check::Missing));
        Self { email: TextEdit::default(), menu: Model::default(), role: None, form }
    }
}

impl Invite {
    fn edit(&mut self, key: &'static str, value: &str) {
        let check = match value {
            "" => Check::Missing,
            _ if key == "email" && !value.contains('@') => Check::Bad("Enter a full address"),
            _ => Check::Ok,
        };
        self.form.on(&key, field::Input::Edit { value: value.into(), check });
    }

    fn error(&self, key: &'static str) -> &'static str {
        match self.form.get(&key).and_then(field::Field::shown) {
            Some(Shown::Missing) => "Required",
            Some(Shown::Bad(message)) => message,
            None => "",
        }
    }

    fn submit(&mut self, tx: &mut Tx) {
        if let Some(key) = self.form.submit().focus {
            tx.focus(key, true);
        }
    }
}

fn roles(chosen: Option<usize>) -> [Item<'static>; 2] {
    std::array::from_fn(|i| Item {
        label: ROLES[i], enabled: true, chosen: chosen == Some(i),
    })
}

fn view(invite: &Invite) -> El {
    let style = theme(false);
    let email = Input::new("email", "Email")
        .required(true)
        .description("We send one invitation")
        .error(invite.error("email"))
        .build(style, &invite.email, |s: &mut Invite| &mut s.email,
            |s, event, tx| match event {
                InputEvent::Change => {
                    let value = s.email.text.clone();
                    s.edit("email", &value);
                }
                InputEvent::Submit => s.submit(tx),
                InputEvent::Focus(_) => {}
            });
    let error = invite.error("role");
    let select = Select::new("role", "Role").error(error)
        .build(style, &invite.menu, &roles(invite.role), |s: &mut Invite, input, tx| {
            if let Some(at) = update(&mut s.menu, "role", &roles(s.role), input, tx) {
                s.role = Some(at);
                s.edit("role", ROLES[at]);
            }
        });
    let role = Field::new("role", "Role").required(true).error(error).build(style, select);
    let send = Controls::new(style)
        .button("send", "Send", ButtonKind::Primary, Invite::submit);
    overlay::root(col().w_full().h_full().items_start().gap(theme::SPACE.card)
        .child(email).child(role).child(send))
}

let _ = view(&Invite::default());
```
