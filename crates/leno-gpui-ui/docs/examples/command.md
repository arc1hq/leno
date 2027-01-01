Bind the shortcut in your app. The dialog starts empty each time and closes when a command runs.

```rust
use gpui::{Context, Entity, Window, div, prelude::*};
use leno_gpui_ui::{
    ButtonKind, Command, CommandDialog, Controls,
    command::{Event, Item, Model},
    theme,
};

struct Editor {
    palette: Entity<Model>,
    ran: String,
}

impl Editor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let palette = cx.new(|cx| Model::new(window, cx));
        cx.subscribe(&palette, |view, _, event: &Event, cx| match event {
            Event::Run(key) => {
                view.ran = key.clone();
                cx.notify();
            }
            Event::Back => {}
        }).detach();
        Self { palette, ran: String::new() }
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = [
            Item::new("new", "New file").keys(&["⌘", "N"]).group(0),
            Item::new("theme", "Change theme").keywords("dark light").group(1),
        ];
        let palette = CommandDialog::new(Command::new("commands", "Commands").groups(&["Files", "View"]))
            .build(theme(false), &self.palette, &items, window, cx);
        let open = Controls::new(theme(false)).button("open", "Search commands", ButtonKind::Outline,
            cx.listener(|view, _, window, cx| {
                view.palette.update(cx, |palette, cx| palette.open(window, cx));
            }));
        div().child(open).child(palette)
    }
}
```

Items of one group follow each other. `keys` only draws a shortcut. To keep the palette in the page, build the `Command` itself. `Event::Back` reports Backspace in an empty field, for palettes with pages.

### Items from a server

Hand an `AsyncOptions` to the model's `set_source`, as Combobox shows, and build the items from what it holds. `loading`, `failed` and `results` set the words.
