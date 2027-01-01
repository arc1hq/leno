# Leno for Rune

`leno-rune` binds input, focus and accessibility to Rune elements. The app supplies state, layout, colors and text.

For styled components, run `cargo install leno-cli`, then `leno init` and `leno add button` in your app. They are copied into `src/ui/` and use this crate. See [leno.rs](https://leno.rs).

[Component index](https://github.com/arc1hq/leno/blob/main/crates/leno-rune/components.md) · [Background editor](https://github.com/arc1hq/leno/blob/main/crates/leno-rune/examples/studio/main.rs) · [Menu example](https://github.com/arc1hq/leno/blob/main/crates/leno-rune/examples/dropdown.rs)

## Install

Rune is used from Git, so this crate is too. `leno init` writes both lines for you. Rune’s address and revision must match exactly, or the types differ.

```toml
[dependencies]
leno-rune = { git = "https://github.com/arc1hq/leno", tag = "v0.1.0" }
rune = { git = "https://github.com/anomalyco/rune.git", rev = "61d168cd43dfa68c2396da70f32c6c43adcbeb22", default-features = false }
```

Choose the Rune features for your platform and fonts, as the [example app](https://github.com/arc1hq/leno/blob/main/examples/settings/Cargo.toml) does. Don’t add `leno` from crates.io next to it. Cargo treats that as a different crate.

## Headless tests

From the workspace root, run the binding tests and capture the background editor overlays offscreen.

```sh
cargo test --locked -p leno-rune
cargo test --locked -p leno-rune --example studio --features rune/tooling -- capture_open --ignored
```

The GPU capture writes `target/studio-menu.png` and `target/studio-popover.png`.

- Background editor — `cargo run -p leno-rune --example studio`
- Local API docs — `cargo doc -p leno-rune --no-deps`

## Bind a button

`button::button` creates an enabled button. Use `button::bind` for explicit status. `Busy` and `Unavailable` remain focusable. `Disabled` removes the tab stop.

```rust
use leno_rune::button;
use rune::{Cx, El, Tx, row, text};

#[derive(Default)]
struct Counter { count: u32 }

fn view(state: &Counter, _: &mut Cx<Counter>) -> El {
    let content = row().key("add").padding(10.0)
        .child(text(format!("Add one ({})", state.count)));
    button::button(content, |state: &mut Counter, _: &mut Tx| {
        state.count += 1;
    })
}

let mut app = rune::Runtime::new(Counter::default(), view, (240.0, 80.0), rune::Env::default());
app.frame(0.0);
app.click("add");
assert_eq!(app.state.count, 1);
```

## Overlays

Call `overlay::root` once on the window container. Rune paints panels there and retains their logical owners for focus and dismissal. Without a target, Rune falls back to the window root and emits a diagnostic.

Style panels before passing them to popup helpers. For a custom overlay or `menu::surface`, call `overlay::mount(owner, panel)`. Mount dialog backdrops before their surfaces.

## Dropdowns

`Dropdown::view` takes a trigger, panel and row builders, a state accessor and a choice handler. Row paths distinguish identical labels in separate submenus.

```rust
use leno_rune::dropdown::{Dropdown, Row};
use rune::{Cx, El, col, row, text};

struct Editor {
    menu: Dropdown,
    selection: Vec<usize>,
}

fn view(editor: &Editor, _: &mut Cx<Editor>) -> El {
    let menu = editor.menu.view(
        row().padding(8.0).child(text("Actions")),
        |_| col().w(180.0).padding(4.0),
        |item, active| {
            let mark = if active { "› " } else { "" };
            row().padding(8.0).child(text(format!("{mark}{}", item.label)))
        },
        |s: &mut Editor| &mut s.menu,
        |s, path, _| s.selection = path.to_vec(),
    );
    leno_rune::overlay::root(col().w_full().h_full().child(menu))
}

let editor = Editor {
    menu: Dropdown::new("actions", vec![
        Row::item("Rename"),
        Row::submenu("Export", vec![Row::item("PDF"), Row::item("SVG")]),
    ]),
    selection: Vec::new(),
};
let mut app = rune::Runtime::new(editor, view, (500.0, 300.0), rune::Env::default());
app.frame(0.0);
app.click("actions");
assert!(app.state.menu.is_open());
```

`Dropdown::context` handles secondary clicks, the Menu key and Shift+F10. Use `menu` to process individual inputs and effects.

### Controlled choices

By default, checkbox and radio rows update before the callback. `controlled(true)` defers changes until approval. Both modes honor the row’s close policy. Use `close_on_click(false)` during validation.

```rust
use leno_rune::dropdown::{Dropdown, Row};

let mut menu = Dropdown::new("view", vec![
    Row::checkbox("Show rulers", false),
    Row::radio("Metric", true),
    Row::radio("Imperial", false),
]).controlled(true);

fn choose(menu: &mut Dropdown, path: &[usize], can_edit: bool) {
    if can_edit {
        menu.accept(path);
    }
}

choose(&mut menu, &[0], false);
assert!(!menu.rows()[0].checked);
choose(&mut menu, &[2], true);
assert!(menu.rows()[2].checked && !menu.rows()[1].checked);
```

Call `accept(path)` once per approved choice or set checked values from app state. Resolve paths to stable IDs before async work. `replace_rows(rows, tx)` closes an open menu, restores trigger focus and replaces the tree.

## Select reordering

`Act::Choose` reports an index into the current options. Store the corresponding key. When options change, pass both key orders to `select::reconcile` in the same update. Labels can repeat.

```rust
use leno_rune::select::{self, Item, List, Mode, Opened, Select};

let rows = [Item { label: "Untitled", chosen: false, enabled: true }; 2];
let list = List { items: &rows, mode: Mode::Single, read_only: false };
let mut field = Select::opened(list, Opened::First);
let mut tx = rune::Tx::default();
let moved = select::reconcile(&mut field, "project", &[12, 42], &[42, 12], list, &mut tx);
assert_eq!(moved, Some(1));
```

Missing, disabled or ambiguous matches clear the highlight and prevent Enter from committing a different option. The list closes if no option is enabled. Preserve field and option IDs so Rune can reveal the moved highlight.

## Popovers

Store `popover::new("details")` in app state. Mount the surface only while open. The popup anchors it to the trigger and assigns stable keys to the trigger, surface and close button.

```rust
use leno_rune::popover::{self, Popup};
use rune::{El, col, text};

struct State { details: Popup }

fn details(s: &mut State) -> &mut Popup { &mut s.details }

fn content(s: &State) -> El {
    let popup = &s.details;
    let root = leno_rune::overlay::root(col().w_full().h_full())
        .child(popup.trigger(text("Details"), details));
    if !popup.is_open() {
        return root;
    }
    let body = col().label("Details").w(220.0).padding(12.0)
        .child(text("Choose a color and adjust the pattern density.").w_full().min_w(0.0).wrap())
        .child(popup.close_button(text("Close"), details));
    root.child(popup.surface(body, details))
}

let state = State { details: popover::new("details") };
let _ = content(&state);
```

## Host responsibilities

- Give controls accessible names and stable keys unique within the window.
- Bind each keyed `text_input` to its persistent `TextEdit` for selection and composition. Connect clickable labels with `label::Label`.
- Validate with `field::Form`. Mark the editor with `El::invalid`, point `El::described_by` at the message and focus the key returned by `submit`.
- Radio groups and tabs propose values. Store accepted values and render them next frame.
- Drive `popover::with_delays` through Rune’s poll hook, e.g. `rt.poll = Some(|state, _, tx| state.details.poll(tx))`. `tooltip::Tooltip` needs the same hook to open on hover, and `toast::Toasts` to close on time. Poll every active timer before combining change flags.
- Poll `carousel::Carousel`, `transfer::Model` and `swipe_actions::Model` from the same hook. To load options, pass an `async_options::AsyncOptions` to the field’s `poll`, and give it the waker from `AppSpec::setup` with `set_waker`.
- Call `Toasts::jump` from `App::on_key_capture`. Rune moves focus between landmarks on F6, and a later handler never sees the key. Call `Toasts::window` from `App::on_focus` to hold timers in the background.
- Set `Slider::inset` to half a thumb when thumbs stop at the ends of the track. Place each thumb along the same shortened travel.

## Status and license

Until 1.0, a new minor version such as 0.2 can break your code.

Apache-2.0. Some bindings adapt interaction patterns from UI SDK core and change them. UI SDK is copyright 2026 Vercel, Inc., under the Apache License 2.0. The package includes it as `LICENSE-ui-sdk`.
