Keep the chosen value in app state. The model tracks focus and highlight independently.

```rust
use leno_rune_ui::{select::{Item, Model, Select, update}, theme};
use rune::El;

#[derive(Default)]
struct Form {
    menu: Model,
    chosen: usize,
}

fn items(chosen: usize) -> [Item<'static>; 2] {
    let labels = ["Viewer", "Editor"];
    std::array::from_fn(|i| Item {
        label: labels[i], enabled: true, chosen: i == chosen,
    })
}

fn role(form: &Form) -> El {
    Select::new("role", "Role")
        .build(theme(false), &form.menu, &items(form.chosen),
            |s: &mut Form, input, tx| {
                if let Some(index) = update(&mut s.menu, "role", &items(s.chosen), input, tx) {
                    s.chosen = index;
                }
            })
}

let _ = role(&Form::default());
```

### Reordering options

Store the chosen key across reorders. Pass the old and new key order to `reconcile` to reveal the moved highlight or clear it for missing or disabled options.

```rust
use leno_rune_ui::select::{Item, Model, reconcile};
use rune::Tx;

fn reorder(menu: &mut Model, tx: &mut Tx, chosen: u32) {
    let old = [41, 52];
    let new = [52, 41];
    let rows = ["Editor", "Viewer"];
    let options = [0, 1].map(|i| Item {
        label: rows[i], enabled: true, chosen: new[i] == chosen,
    });
    reconcile(menu, "role", &old, &new, &options, tx);
}
```
