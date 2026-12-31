Panes fill their parent, so give it a size. Drag a divider, or focus it and use the arrow keys. Return hides a pane that is `collapsible` and brings it back.

```rust
use leno_rune_ui::{Resizable, label, resizable::{Model, Pane}, theme};
use rune::{Cx, El, Env, Key, Runtime, col};

struct Project {
    panes: Model,
    saved: Vec<f32>,
}

fn view(project: &Project, _: &mut Cx<Project>) -> El {
    let style = theme(false);
    let text = |words| label(words, theme::TYPE.body, style.ink);
    let panes = Resizable::new(style, "project", "Project")
        .grip(true)
        .pane("Files", Pane::new(0.25).min(90.0).collapsible(), text("Files"))
        .pane("Editor", Pane::new(0.75), text("Editor"))
        .build(&project.panes, |s: &mut Project, event, tx| {
            if s.panes.on(event, tx) {
                s.saved = s.panes.shares().to_vec();
            }
        });
    col().size(400.0, 240.0).child(panes)
}

let project = Project { panes: Model::default(), saved: Vec::new() };
let mut app = Runtime::new(project, view, (400.0, 240.0), Env::default());
app.frame(0.0);
app.key(Key::Tab.into());
app.key(Key::Enter.into());
app.frame(0.0);
assert!(app.state.panes.collapsed(0));
```

Save `shares` and pass them to `Model::restored` to open with the same layout.
