# leno

Dependency-free UI state machines: menus, lists, dialogs, sliders, drag and drop and more. The host supplies input and applies returned effects, so they work with any renderer.

```sh
cargo add leno
```

Leno also has bindings for Rune and GPUI, and styled components that you copy into your app. For those, start with `cargo install leno-cli` and `leno init`. See [leno.rs](https://leno.rs).

## Modules

- `behavior` implements individual interactions. Each module includes executable examples.
- `pattern` composes behaviors into models such as `menu` and `checkbox`.
- `util` provides time, dates, colors, undo, text matching, highlights and gesture math.

See [behaviors.md](https://github.com/arc1hq/leno/blob/main/crates/leno/behaviors.md) for the UI SDK mappings and source credits.

## Host contract

- Keep application data and focus in the host.
- Supply time as `Ms`. Schedule wakeups for reported deadlines.
- Express `Point` (`[x, y]`) and `Rect` (`[x, y, width, height]`) in one coordinate space per model.

## Menu

```rust
use leno::Reason;
use leno::behavior::listbox::{Input as List, Reveal};
use leno::behavior::roving::Nav;
use leno::pattern::menu::{Act, Input, Menu, Opened, Row};

let rows = [Row::item("Rename"), Row::separator(), Row::item("Delete")];
let mut menu = Menu::below("actions", Opened::First);
assert_eq!(menu.highlight(0, &rows), Some(0));

let acts = menu.on(Input::List(0, List::Nav(Nav::Next)), &rows, &[]);
assert_eq!(acts, [Act::Show { depth: 0, reveal: Reveal::Head(2) }]);

let acts = menu.on(Input::List(0, List::Activate), &rows, &[]);
assert_eq!(acts, [Act::Choose { depth: 0, at: 2, close: true }]);

menu.close(Reason::ItemPress);
assert!(!menu.is_open());
```

`Act::Choose` reports a choice and does not close the menu. When `close` is true, the host calls `Menu::close`.

The host sends `Input::Rest` once the pointer has stayed on a row, after `OPEN_DELAY` for a submenu row and `REST_DELAY` for any other. The third argument of `Menu::on` holds the bounds of the open submenu for each depth, which keep it open while the pointer crosses toward it. Pass `&[]` when there is no pointer.

## Selecting items on a canvas

Keep geometry in screen coordinates while dragging. The draft rectangle is relative to the surface origin. Add the origin before passing it to `Viewport::rect_of` to save it in canvas coordinates. Only update the selection on release.

```rust
use leno::behavior::{choice, lasso, viewport};

let origin = [40.0, 20.0];
let mut view = viewport::Viewport::new([40.0, 20.0, 800.0, 600.0]);
view.on(viewport::Input::ZoomTo { zoom: 2.0, at: Some(origin) });
let items = [("A", [60.0, 40.0, 20.0, 20.0]), ("B", [160.0, 40.0, 20.0, 20.0])];
let mut selected = choice::Choice::multiple(vec!["B"]);
let mut tool = lasso::Lasso::default();
tool.begin(1, origin, origin, items, selected.value(), true);
let at = view.to_screen([25.0, 25.0]);
assert_eq!(tool.on(lasso::Input::Move { pointer: 1, at }), lasso::Effect::Capture(1));
assert_eq!(selected.value(), ["B"]);
if let lasso::Effect::Select(keys) = tool.on(lasso::Input::Up(1)) {
    selected.on(choice::Input::Set(keys));
}
assert_eq!(selected.value(), ["B", "A"]);
```

## Status and license

Until 1.0, a new minor version such as 0.2 can break your code.

Apache-2.0. The logic and its test scenarios are translated from UI SDK core and changed. UI SDK is copyright 2026 Vercel, Inc., under the Apache License 2.0. The package includes it as `LICENSE-ui-sdk`.
