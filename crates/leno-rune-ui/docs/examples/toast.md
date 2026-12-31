Mount one `Toaster` per window, after the other content in the overlay root. Add toasts from any handler.

```rust
use leno_rune::overlay;
use leno_rune_ui::{ButtonKind, Controls, Toast, Toaster, Toasts, theme, toast::Kind};
use rune::{Cx, El, Env, Runtime, col};

struct Mail {
    toasts: Toasts,
    archived: bool,
}

fn toasts(mail: &mut Mail) -> &mut Toasts {
    &mut mail.toasts
}

fn view(mail: &Mail, _: &mut Cx<Mail>) -> El {
    let style = theme(false);
    let archive = Controls::new(style).button("archive", "Archive", ButtonKind::Outline,
        |s: &mut Mail, tx| {
            s.archived = true;
            let done = Toast::new("Archived").kind(Kind::Success).action("Undo");
            s.toasts.add(done.id("archived"), tx);
        });
    let toaster = Toaster::new(style)
        .on_action(|s: &mut Mail, id, tx| {
            s.archived = false;
            s.toasts.close(id, tx);
        })
        .build(&mail.toasts, toasts);
    overlay::root(col().w_full().h_full()
        .on_key_preview(|s: &mut Mail, key, tx| s.toasts.jump(key, tx))
        .child(archive).child(toaster))
}

let mail = Mail { toasts: Toasts::new(), archived: false };
let mut app = Runtime::new(mail, view, (500.0, 300.0), Env::default());
app.poll = Some(|mail, _, tx| mail.toasts.poll(tx));
app.frame(0.0);

app.click("archive");
app.frame(0.0);
assert!(app.state.toasts.is_open("archived"));
app.click("toast-archived-action");
app.frame(0.0);
assert!(!app.state.archived && !app.state.toasts.is_open("archived"));
```

In a real window, connect these hooks on `rune::App`:

```rust
# use leno_rune_ui::Toasts;
# struct Mail { toasts: Toasts }
fn connect(app: rune::App<Mail>) -> rune::App<Mail> {
    app.on_key_capture(|mail, key, tx| mail.toasts.jump(key, tx))
        .on_focus(|mail, active, tx| mail.toasts.window(active, tx))
}
```

The first lets F6 move to the stack from anywhere, so the root needs no `on_key_preview`. The second pauses timers while the window is in the background.

Toasts stay visible above an open dialog, but the dialog keeps the input. Pressing a toast there counts as a press outside the dialog.

For work with an outcome, keep the id that `loading` returns and pass it to `settle`:

```rust
# use leno_rune_ui::{Toast, Toasts, toast::{Kind, Priority}};
fn finish(toasts: &mut Toasts, id: &str, saved: bool, tx: &mut rune::Tx) {
    let outcome = if saved {
        Toast::new("Saved").kind(Kind::Success)
    } else {
        Toast::new("Could not save").kind(Kind::Error).priority(Priority::High)
    };
    toasts.settle(id, outcome, tx);
}

let (mut toasts, mut tx) = (Toasts::new(), rune::Tx::default());
let id = toasts.loading(Toast::new("Saving"), &mut tx);
finish(&mut toasts, &id, true, &mut tx);
assert_eq!(toasts.get(&id).unwrap().title, "Saved");
```
