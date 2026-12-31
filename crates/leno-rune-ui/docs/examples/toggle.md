Keep the name the same in both states. The button reports whether it is pressed.

```rust
use leno_rune_ui::{Controls, theme};
use rune::El;

struct Player { muted: bool }

fn mute(player: &Player) -> El {
    Controls::new(theme(false)).toggle("mute", "Mute", player.muted,
        |player: &mut Player, muted, _| player.muted = muted)
}

let _ = mute(&Player { muted: false });
```

### Group

`Model::multiple` lets any number stay pressed. `Model::single` allows one.

```rust
use leno_rune_ui::{ToggleGroup, theme, toggle::{Input, Model}};
use rune::El;

struct Editor { formats: Model }

fn formats(editor: &Editor) -> El {
    ToggleGroup::new(theme(false), "formats", "Text format")
        .item("bold", "Bold")
        .item("italic", "Italic")
        .build(&editor.formats, |editor: &mut Editor, key, _| {
            editor.formats.on(Input::Press(key.to_owned()));
        })
}

let editor = Editor { formats: Model::multiple(vec!["bold".into()]) };
let _ = formats(&editor);
```
