# Preview

Preview values on hover or keyboard navigation while preserving the saved choice.

## Navigate and commit

Render `current()` when present, falling back to the saved key. Pass that key with each input to avoid previewing the current choice.

```rust
use leno::behavior::preview::{Effect, Input, Preview, Reason};

let mut preview = Preview::default();
let saved = "list";
let effects = preview.on(Input::Navigate("grid"), Some(&saved), |_| true);
assert_eq!(effects, [
    Effect::Preview(Some("grid"), Reason::Navigation),
    Effect::Announce("grid"),
]);
assert_eq!(preview.current(), Some(&"grid"));

let commit = preview.on(Input::Activate(saved), Some(&saved), |_| true);
assert_eq!(commit, [
    Effect::Choose("grid"),
    Effect::Preview(None, Reason::Press),
]);
assert_eq!(preview.current(), None);
```

Save on `Choose`. For `Announce`, send the option label to a localized live region or use `message(label)` for English. Hover stays silent.

## Preview a choice

Measure choices in one coordinate space on pointer down. Capture the pointer to receive releases outside the target. The release position determines the choice even without intervening moves.

```rust
use leno::behavior::preview::{Effect, Input, Preview, Reason};

let mut preview = Preview::default();
let boxes = vec![
    (1, [0.0, 0.0, 20.0, 20.0]),
    (2, [24.0, 0.0, 20.0, 20.0]),
];
preview.on(Input::Down { key: 1, boxes }, None, |_| true);
assert!(preview.dragging());
let effects = preview.on(Input::Up([30.0, 5.0]), None, |_| true);
assert_eq!(effects, [
    Effect::Choose(2),
    Effect::Preview(None, Reason::Press),
]);
assert!(!preview.dragging());
```

If the layout changes during a drag, cancel before using fresh measurements. A release on a disabled option or outside every box clears the preview without committing.

## Cancel or refuse a change

Use `on_checked` to accept or reject individual proposals. Refusing `Choose` can still leave a separate proposal to clear the preview. Escape, focus leaving the whole control and pointer cancellation also end an active drag. Focus moving between two options stays inside the control.

| Input | What it means |
| --- | --- |
| `Hover`, `Navigate`, `Show` | Try an enabled alternative by pointer, keyboard or code |
| `Choose(Some(key))` | Prefer the explicit key over any preview |
| `Activate(key)` | Prefer the preview and fall back to the supplied key |
| `Clear` | Remove the temporary value |
| `Cancel`, `Escape`, `Blur` | End a drag and request that the temporary value be cleared |
