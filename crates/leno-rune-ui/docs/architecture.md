# Architecture

The app owns the value. A checkbox shows how Leno splits the state transition, event handling and drawing between crates.

## Behavior

`leno::behavior::choice::Checked` determines the next value on activation. Both framework adapters re-export it. The rule runs without a window.

```rust
use leno_rune::checkbox::Checked;

assert!(Checked::Off.pressed());
assert!(Checked::Mixed.pressed());
assert!(!Checked::On.pressed());
```

## Headless Rune component

`leno-rune` binds a Rune element to the behavior. It sets the checkbox role, checked state and focusability, then sends the proposed value on press. Supply the visible content and focus styling.

```rust
use leno_rune::checkbox::checkbox;
use rune::{El, row, text};

struct Settings { sync: bool }

fn sync(settings: &Settings) -> El {
    let caption = if settings.sync { "Sync files: on" } else { "Sync files: off" };
    let face = row().key("sync").label("Sync files")
        .child(text(caption).a11y_hidden());

    checkbox(face, settings.sync, |s: &mut Settings, next, _| s.sync = next)
}
```

## Theme

`leno-theme` supplies colors, typography, dimensions and motion to both renderers. Adjust these independently of the checkbox value.

```rust
use leno_theme::{Density, Palette, Theme};

let style = Theme::new(Palette::new(false))
    .with_density(Density::Compact)
    .with_motion_scale(0.0);
```

## Styled Rune control

The checkbox in your `ui` module builds the mark, label, hover and focus feedback, then binds the same headless checkbox. `palette` converts the shared colors to Rune colors. Reuse the resolved controls across the view.

```rust
use leno_rune_ui::{Controls, palette, theme::Theme};
use rune::El;

struct Settings { sync: bool }

fn sync(settings: &Settings, style: Theme) -> El {
    Controls::new(palette(style)).checkbox(
        "sync", "Sync files", settings.sync,
        |s: &mut Settings, next, _| s.sync = next,
    )
}
```

For custom controls, use the bindings in `leno_rune`. `leno_rune_ui::theme` re-exports `leno_theme`. GPUI uses the same behavior and theme through `leno-gpui` and its own controls.

## Selection model

Derive the parent checkbox state from `Group` and stable row keys. The second argument to `press_parent` lists disabled keys. The third press restores the initial partial selection.

```rust
use leno_rune::checkbox::{Checked, Group};

let files = ["notes", "draft", "cover"];
let mut selected = Group::new(vec!["draft"]);
assert_eq!(selected.parent(&files), Checked::Mixed);

selected.press_parent(&files, &[]);
assert_eq!(selected.parent(&files), Checked::On);
selected.press_parent(&files, &[]);
assert_eq!(selected.parent(&files), Checked::Off);
selected.press_parent(&files, &[]);
assert_eq!(selected.checked(), &["draft"]);
```
