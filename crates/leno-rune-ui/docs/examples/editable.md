Rename something where it stands. The app keeps the name, and the model keeps the draft.

```rust
use leno_rune_ui::{Editable, editable::Model, theme, theme::TYPE};
use rune::{Cx, El, Env, Key, Runtime};

struct Project {
    name: String,
    edit: Model<()>,
}

fn check((): &(), text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Enter a name".into());
    }
    Ok(())
}

fn view(project: &Project, _: &mut Cx<Project>) -> El {
    Editable::new(theme(false), "name", "Project name")
        .font(TYPE.heading)
        .build(&project.edit, (), &project.name, |s: &mut Project| &mut s.edit,
            |s, event, tx| {
                if let Some(save) = s.edit.on(event, check, tx) {
                    s.name = save.text;
                }
            })
}

let project = Project { name: "Website".into(), edit: Model::new("name-field") };
let mut app = Runtime::new(project, view, (240.0, 80.0), Env::default());
app.frame(0.0);
for key in [Key::Tab, Key::Enter, Key::Text("Docs".into()), Key::Enter] {
    app.key(key.into());
    app.frame(0.0);
}
assert_eq!(app.state.name, "Docs");
```

For a list, keep one model, pass each row's id as the item, and find the row by `Save::item`. If names are saved elsewhere, show `.pending(true)` until the answer comes, and call `Model::reopen` with the draft and a reason if it fails.
