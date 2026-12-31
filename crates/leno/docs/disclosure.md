# Disclosure

Track expansion for one panel with `Disclosure` or a keyed accordion with `Disclosures`.

## Expand one section

Use `Toggle` for the trigger and `Open` for repeatable commands such as “Show advanced settings”.

```rust
use leno::behavior::disclosure::{Disclosure, Input};

let mut advanced = Disclosure::new(false);
assert!(advanced.on(Input::Toggle));
assert!(!advanced.on(Input::Open));
assert!(advanced.is_open());
assert!(advanced.on(Input::Close));
assert!(!advanced.is_open());
```

`on` reports whether the state changed. Use `is_open()` for both the expanded state and panel visibility.

## Coordinate an accordion

A single-open accordion closes the previous section before opening another. Toggling the open section can collapse all sections.

```rust
use leno::behavior::disclosure::{Disclosures, Effect, Input};

let mut settings = Disclosures::single();
settings.on(&"Size", Input::Open);
assert_eq!(
    settings.on(&"Color", Input::Toggle),
    [Effect::Closed("Size"), Effect::Opened("Color")],
);
assert_eq!(settings.open(), ["Color"]);
settings.on(&"Color", Input::Toggle);
assert!(settings.open().is_empty());
```

## Render and restore focus

Key sections by identity across reorders. Send `Close` before retiring an open key. Link each trigger to its panel in the accessibility tree. Before hiding a panel, return focus to its trigger only if focus is still inside.

For an animated panel, send each effect to the corresponding `Presence` model. Measure changing content in the renderer and keep the exiting panel mounted but unavailable to input. A browser adapter can translate a search match in a hidden region into `Open`.

| API | Behavior |
| --- | --- |
| `Disclosure::new(open)` | Start a single section with a chosen state. |
| `Disclosures::new()` | Permit several sections to stay expanded. |
| `Disclosures::single()` | Keep at most one section expanded. |
| `on(&key, input)` | Return ordered changes. Redundant opens or closes produce none. |
| `open()`, `is_open(&key)` | Read the expanded keys or test one section. |
