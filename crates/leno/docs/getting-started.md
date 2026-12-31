# Your first behavior

Test a disclosure’s open state and transitions without a window.

## Try a disclosure

In a binary that depends on `leno`, put this in `src/main.rs`. `on` reports a state change, so opening an already open panel returns `false`.

```rust
use leno::behavior::disclosure::{Disclosure, Input};

fn main() {
    let mut details = Disclosure::new(false);
    assert!(details.on(Input::Open));
    assert!(!details.on(Input::Open));
    assert!(details.is_open());

    assert!(details.on(Input::Toggle));
    assert!(!details.is_open());
}
```

`cargo run` exits silently if the assertions pass. In a UI, store the disclosure in app state, send `Toggle` on activation and derive both the trigger’s expanded state and panel visibility from `is_open()`.

## Find the right level

| You need | Start with |
| --- | --- |
| One interaction, such as choosing a range | A behavior in `leno::behavior` |
| Coordinated interactions, such as a nested menu | A pattern in `leno::pattern` |
| Text matching, gesture math or time | A helper in `leno::util` |
| A control wired to real Rune elements | A primitive in `leno_rune` |
| A light or dark palette for your renderer | `leno_theme::Palette` |
| A styled Rune or GPUI control | [`leno add`](https://leno.rs/docs/installation), which copies it into your app |

For a custom searchable picker, pair `leno::pattern::combobox::Combobox` with your renderer’s input, list and selection display.

## Run the examples

In a clone of the [repository](https://github.com/arc1hq/leno), test the core guides and drive the menu example with simulated key presses.

```sh
cargo test -p leno --doc
cargo run -p leno --example menu -- down right down enter
```
