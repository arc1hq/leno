# Popup

Share a panel across triggers, switching content and position without reopening it.

## Share a popover between rows

Store one `PopupController<K, P, R>` per panel. Each trigger has a stable key `K` and payload `P`. A close can return `R`. Both `P` and `R` default to `()`.

These rows share a file inspector.

```rust
use leno::Ms;
use leno::behavior::popup_controller::{
    Effect, Input, Interaction, Options, PopupController, Source, Trigger,
};

let mut inspector = PopupController::<u8, &str>::new(Options::default());
for (key, file) in [(1, "Report.pdf"), (2, "Notes.txt")] {
    inspector.register(Trigger {
        key,
        payload: Some(file),
        disabled: false,
    });
}

let press = |key| Input::Interact(Interaction::Press(key, Source::Keyboard));
let opened = inspector.on(press(1), Ms(0));
assert!(opened.contains(&Effect::Changed(true)));
let session = inspector.session();

let moved = inspector.on(press(2), Ms(100));
assert!(moved.contains(&Effect::Reposition));
assert_eq!(inspector.payload(), Some(&"Notes.txt"));
assert_eq!(inspector.session(), session);
assert!(inspector.expanded(&2));

inspector.on(Input::Interact(Interaction::Escape), Ms(150));
assert!(!inspector.is_open());
```

Call `register` to update a trigger and `unregister` when its row disappears. Expose `expanded(&key)` and link the trigger to the mounted panel with `controls(&key)`, including during exit.

## Choose what opens

Set `Options::preset` before creating the controller. The preset guides focus, dismissal and placement. The host draws the parts and supplies their accessible names.

| Preset | How to open | Focus and keyboard |
| --- | --- | --- |
| `Popover` (default) | Press the trigger. Set `hover` to also open on hover. | Tab can move between trigger, panel and page. |
| `Dialog` | Press a trigger or send `Input::Open`. | Trap Tab and make the background inert by default. |
| `Tooltip` | Hover or focus the trigger by keyboard. | Leave focus on the trigger. Escape dismisses the label. |
| `HoverCard` | Rest the pointer or keyboard focus on the trigger. | Tab can enter interactive content. |
| `Menu`, `Select` | Let the menu or list open the popup. | Tab closes it. The list handles arrows and selection. |

For custom modal alerts or drawers, set `modal: Some(leno::Modal::On.into())` with `Preset::AlertDialog` or `Preset::Drawer`. `leno_rune::alert_dialog::new` enables modality automatically. Drawers require a custom controller binding.

## Control a change

`on` accepts requests automatically. Use `on_with` to veto a close while a draft has unsaved edits.

```rust
use leno::Ms;
use leno::behavior::popup_controller::{
    Effect, Input, Interaction, Options, PopupController, Request,
};

let mut editor = PopupController::<()>::new(Options {
    open: Some(false),
    ..Options::default()
});
editor.on(Input::Open(Default::default()), Ms(0));
assert!(editor.latest());
assert!(!editor.is_open());

editor.on(Input::Sync(true), Ms(1));
let dirty = true;
let effects = editor.on_with(Input::Interact(Interaction::Escape), Ms(2), |req| {
    !dirty || !matches!(req, Request::Close(_))
});
assert!(effects.iter().any(|e| matches!(e, Effect::Requested(_))));
assert!(editor.is_open());
```

With `open: Some(value)`, confirm state via `Input::Sync(value)`. `latest()` includes requests until `Input::EndTick`. With `open: None`, accepted changes apply immediately.

- `Requested` records an attempt, even when vetoed. Observe `Changed` for committed visibility.
- A trigger with data proposes its payload before opening. Refusing the payload alone still allows a trigger switch. Refusing the open restores the previous payload.
- For a dialog with unsaved changes, `dismissible: false` blocks Escape, outside presses, Back and swipe. Use `DismissAttempt` to explain why. An explicit Close button still works.

## Place the panel

On `Effect::Reposition`, measure the trigger and panel in the same coordinate space as the viewport. Rectangles use `[x, y, width, height]`. Repeat the calculation when scrolling or resizing moves the anchor.

```rust
use leno::Side;
use leno::behavior::popup_controller::{Options, PopupController};

let popup = PopupController::<()>::new(Options::default());
let trigger = [120.0, 260.0, 80.0, 24.0];
let viewport = [0.0, 0.0, 320.0, 300.0];
let placed = popup.place(trigger, [160.0, 80.0], viewport, None).unwrap();

assert_eq!(placed.side, Side::Top);
assert_eq!(placed.rect, [80.0, 176.0, 160.0, 80.0]);
assert_eq!(placed.origin, [80.0, 84.0]);
```

The panel flips above the trigger. Its local transform origin sits four points below the bottom edge at the trigger. Constrain large content with `available` and remeasure. Dialogs and sheets have no anchor.

Call `set_bridge(trigger, placed.rect)` after layout. Forward pointer moves across the gap while `tracking_pointer()` is true. Send `Interaction::WindowBlur` even when closed to cancel pending hover timers.

## Route focus and dismissal

Process effects in order. A nested menu should close on the first Escape and leave its parent dialog open.

| Effect | Host action |
| --- | --- |
| `Layer(policy)` | Register or update the surface. Apply the policy's focus trap, scroll lock and pointer rules. |
| `InitialFocus(target)` | Focus the requested part once mounted. Report focus changes with `Interaction::Focus`. |
| `Tab(action)` | Move focus as requested. Use a separate roving group for arrow keys inside a toolbar. |
| `ReturnFocus(mode, targets)` | Respect the timing in `mode`. Use `targets.resolve` to skip unavailable targets. |
| `ReleaseLayer` | Stop routing keyboard input to the closing panel. |
| `Settled(session, close)` | Deliver the result once, even if an exit animation is still running. |

Order `surface(key, parent)` entries back to front. `Surface::escape_target` chooses one Escape recipient. Pass the stack to `PressRouter` on down, up and click. Forward `Interaction::Outside` for each dismissal. Honor `consume` to block clicks behind a modal.

For stacking and dismissal alone, use `leno::behavior::layer::Layers`. Set parents via `Layer::inside`. Send `layer::Input::Close` after the owner accepts dismissal.

## Test the exit without a window

After each input, schedule `Input::Wake` at the next monotonic `wake_at()` deadline or cancel the timer if none remains. Closed popups may still need a final wake.

```rust
use leno::{Ms, Reason};
use leno::behavior::popup_controller::{
    Effect, Input, Motion, Options, PopupController,
};

let mut panel = PopupController::<()>::new(Options {
    motion: Motion { exit: Ms(80), ..Motion::default() },
    ..Options::default()
});
panel.on(Input::Open(Default::default()), Ms(0));
panel.on(Input::SetOpen(false, Reason::ClosePress), Ms(20));
assert!(!panel.is_open() && panel.mounted());
assert_eq!(panel.wake_at(), Some(Ms(100)));

let effects = panel.on(Input::Wake, Ms(100));
assert!(effects.contains(&Effect::Complete(false)));
assert!(!panel.mounted());
```

Report `Input::Finished` with the original animation and part. Reopening cancels the old exit and stale completions are ignored. For deferred content, send `Unbind` before opening and `Bind` when ready. Dispose with `Destroy`.

## Use just the open state

Use `leno::Popup` to track the active trigger when the host owns focus, placement and dismissal. Apply or drop each proposal.

```rust
use leno::{Popup, Reason};

let mut panel = Popup::closed();
let proposal = panel.ask_open("filters", Reason::TriggerPress).unwrap();
assert!(!panel.is_open());
panel.apply(proposal);
assert!(panel.open_from(&"filters"));
assert!(panel.ask_open("filters", Reason::TriggerPress).is_none());
```

`active()` remembers the last trigger after closing. Use `open_from` when rendering its expanded state.
