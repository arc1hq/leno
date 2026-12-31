Derive the parent state from the children. `press_parent` cycles through all, none and the last partial selection.

```rust
use leno_rune::checkbox::Group;
use leno_rune_ui::{Controls, checkbox_group, theme};
use rune::El;

const FILE_TYPES: [&str; 3] = ["Documents", "Images", "Videos"];

struct Filter {
    file_types: Group<&'static str>,
}

fn view(filter: &Filter) -> El {
    let controls = Controls::new(theme(false));
    let all = controls.checkbox(
        "select-all",
        "Select all",
        filter.file_types.parent(&FILE_TYPES),
        |filter: &mut Filter, _, _| filter.file_types.press_parent(&FILE_TYPES, &[]),
    );
    let items = FILE_TYPES.map(|kind| {
        controls.checkbox(
            kind,
            kind,
            filter.file_types.is_checked(&kind),
            move |filter: &mut Filter, _, _| filter.file_types.press(&kind),
        )
    });
    checkbox_group("File types", std::iter::once(all).chain(items))
}

let _ = view(&Filter { file_types: Group::new(vec!["Images"]) });
```
