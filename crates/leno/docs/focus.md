# Initial focus

Choose a popup’s initial focus target from its opening reason and available controls.

## Choose a destination

For a custom `Popup`, pass the opening reason and whether the panel has focusable descendants to `initial`. Recheck the target after mounting.

```rust
use leno::{Popup, Reason};
use leno::behavior::focus::{Initial, initial, moves_in};

let mut panel = Popup::closed();
panel.open("options", Reason::TriggerPress);
assert!(moves_in(panel.reason()));
assert_eq!(initial(panel.reason(), true), Initial::First);
assert_eq!(initial(panel.reason(), false), Initial::Popup);

panel.close(Reason::EscapeKey);
panel.open("help", Reason::TriggerHover);
assert_eq!(initial(panel.reason(), true), Initial::Stay);
assert!(!moves_in(panel.reason()));
```

Check `moves_in` before measuring descendants. Hover and trigger focus are passive. `Reason::Imperative` and `Reason::None` follow the explicit press policy.

## Honor the popup preset

Touch can focus the popover container to avoid opening the software keyboard. A combobox keeps focus in its input as suggestions appear.

```rust
use leno::behavior::focus::Initial;
use leno::behavior::popup_controller::{Opener, Preset};

assert_eq!(Opener::Touch.initial(Preset::Popover, true), Initial::Popup);
assert_eq!(Opener::Keyboard.initial(Preset::Popover, true), Initial::First);
assert_eq!(Opener::Keyboard.initial(Preset::Combobox, true), Initial::Stay);
```

With `PopupController`, follow `InitialFocus` once. Discard pending requests if focus already entered the panel or the panel closed during mounting.

## Apply the decision

| Value | Host action |
| --- | --- |
| `Initial::First` | Focus the first available descendant in navigation order. |
| `Initial::Popup` | Give the panel a programmatic focus target with an accessible name. |
| `Initial::Stay` | Leave the current focus alone. |

After entry, use `RovingFocus` for arrow navigation. On close, follow the controller’s return-focus instructions or the host’s dismissal policy.
