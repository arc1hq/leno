# Layers

Route Escape and outside presses through one stack of popup layers per window.

## Dismiss the innermost popup

A nested menu receives Escape before its dialog. Send `Close` only after the owner accepts dismissal so the next Escape can reach the dialog.

```rust
use leno::Reason;
use leno::behavior::layer::{Effect, Input, Layer, Layers};

let mut layers = Layers::default();
layers.on(Input::Open(Layer::kept("settings").modal(true)));
layers.on(Input::Open(Layer::transient("font").inside("settings")));
let escape = || Input::Escape { deaf: vec![] };

assert_eq!(layers.on(escape()), [Effect::Dismiss("font", Reason::EscapeKey)]);
assert_eq!(layers.top(), Some(&"font"));
layers.on(Input::Close("font"));
assert_eq!(layers.on(escape()), [Effect::Dismiss("settings", Reason::EscapeKey)]);
```

List layers to skip for this Escape in `deaf`. If no layer can receive it, the result is `Pass` unless the host registered `Root(true)`.

## Route an outside press

Hit test the press once. For each candidate layer, set `heard` to its key and `landed` to the same hit result. A child’s trigger counts as inside its parent even if the child was rendered through a portal.

```rust
use leno::Reason;
use leno::behavior::layer::{Effect, Input, Landed, Layer, Layers};

let mut layers = Layers::default();
layers.on(Input::Open(Layer::transient("menu")));
layers.on(Input::Open(Layer::transient("export").inside("menu")));
let press = |heard, landed| Input::Outside { heard, landed };

assert!(layers.on(press("menu", Landed::Trigger("export"))).is_empty());
assert_eq!(
    layers.on(press("export", Landed::In("menu"))),
    [Effect::Dismiss("export", Reason::OutsidePress)]
);
```

## Choose a layer policy

Process requests from the top down. Assign stable keys and declare parents with `inside`. Reopening a key updates it in place. Closing a parent transfers children to the next ancestor. Retire children explicitly to close them too.

| API | Policy |
| --- | --- |
| `Layer::transient` | Can dismiss on Escape, outside press or window blur. |
| `Layer::kept` | Ignores outside press and blur. Can still receive Escape. |
| `modal(true)` | Protect unrelated lower layers from outside presses. The host still blocks interaction with the background. |
| `Input::Blur` | Request dismissal of transient layers, newest first, with `Reason::FocusOut`. |
| `keys()`, `layers()` | Inspect registrations in stack order. Reverse `layers()` for top-first traversal. |

Use the popup controller’s `PressRouter` when a gesture needs distinct down and release handling. The stack alone cannot tell whether a press hit a scrollbar, crossed a backdrop or began on a different surface.
