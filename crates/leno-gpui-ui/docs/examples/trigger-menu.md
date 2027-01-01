Create the menu with the editor of any text field. It follows the editor, and the field needs nothing else.

```rust
use gpui::{Context, Entity, Window, div, prelude::*};
use leno_gpui_ui::{
    Textarea, TriggerMenu, theme,
    input::Editor,
    trigger_menu::{Boundary, Event, Item, Model, Rule},
};

struct Comment {
    editor: Entity<Editor>,
    menu: Entity<Model>,
}

impl Comment {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::multiline("", window, cx));
        let rules = [Rule::new("@"), Rule::new("/").boundary(Boundary::Start)];
        let menu = cx.new(|cx| Model::new(&editor, rules, window, cx));
        cx.subscribe_in(&menu, window, |_, menu, event: &Event, window, cx| {
            let sign = if event.found.rule == 0 { "@" } else { "/" };
            let text = format!("{sign}{}", event.key);
            menu.update(cx, |menu, cx| menu.insert(&event.found, text.as_str(), window, cx));
        }).detach();
        Self { editor, menu }
    }
}

impl Render for Comment {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rule = self.menu.read(cx).active().map(|found| found.rule);
        let items = match rule {
            Some(0) => vec![
                Item::new("ada", "Ada Lovelace").description("Engine").group(0),
                Item::new("grace", "Grace Hopper").description("Compilers").group(0),
                Item::new("docs", "Docs team").icon(|| "#").group(1),
            ],
            Some(_) => vec![Item::new("close", "Close issue").keywords("done")],
            None => Vec::new(),
        };
        let field = Textarea::new("comment", "Comment")
            .placeholder("Type @ for people or / for commands")
            .build(theme(false), &self.editor, window, cx);
        let menu = TriggerMenu::new("suggestions", "Suggestions")
            .groups(&["People", "Teams"])
            .build(theme(false), &self.menu, &items, window, cx);
        div().child(field).child(menu)
    }
}
```

`insert` replaces the trigger and what was typed after it, and undo takes it back in one step. To refuse a choice, or to run a command instead of writing it, leave out the call.

When a server does the search, call `set_matching(Matching::External)` on the model and look up `found.query`. With `.empty("")` no list shows until there is a match.
