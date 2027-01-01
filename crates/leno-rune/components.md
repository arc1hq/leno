# Rune bindings

Import these modules from `leno_rune` to bind your own elements. The [quick start](README.md) includes runnable examples. [leno-rune-ui](../leno-rune-ui/README.md) uses these bindings for its styled controls.

Menu, dropdown, select, listbox and tab bindings run host key handlers first. Return `true` to consume a shortcut. Return `false` to let the binding handle the key. Input, select and listbox bindings preserve host focus callbacks.

## Controls

| Binding | How to use it |
| --- | --- |
| [button](src/button.rs) | Use `button` for a single action or `bind` for explicit status. Compose a button group from individually keyed buttons. |
| [toggle](src/toggle.rs) | Bind a button that stays pressed and accept a proposed boolean. Wrap several in `group` to share one Tab stop. |
| [checkbox](src/checkbox.rs) | Bind a boolean or mixed state. Use `parent` and `item` for grouped selection. |
| [switch](src/switch.rs) | Pass the current setting and accept a proposed boolean in the callback. |
| [radio](src/radio.rs) | Wrap items in a group to move focus and selection together. Use `in_toolbar` when the surrounding focus group handles navigation. |
| [input](src/input.rs) | Bind a Rune editor to change, focus and submit events. Use `textarea` for multiline text, where Return inserts a line and Command-Return or Ctrl-Return submits, `password` with `reveal` for a secret, and `clear` for a separate reset action. |
| [number](src/number.rs) | Bind a centered editor with `control` and each button with `stepper`. The model parses, steps and formats the value. |
| [otp](src/otp.rs) | Lay one transparent editor over the slots with `control` and draw them from `Model::code`. |
| [tabs](src/tabs.rs) | Pair a tab list with its selected panel. Choose automatic activation or wait for an explicit press. |
| [disclosure](src/disclosure.rs) | Bind a `trigger` and mount its `panel` while open. Use `Disclosures` for a list with one or many open items. |
| [dropdown](src/dropdown.rs) | Render an action menu with `Dropdown::view` or attach a context menu with `Dropdown::context`. The callback receives the path of row indices. |
| [menubar](src/menubar.rs) | Pass the triggers and rows of every menu to `Menubar::view`. The callback receives the menu and the path of row indices, and your state keeps the checks. |
| [toolbar](src/toolbar.rs) | Wrap buttons and toggles in `toolbar` to share one Tab stop, and name the ones that belong together with `group`. |
| [select](src/select.rs) | Keep focus on the trigger, mount the list while open and send events to `Select::on`. |
| [combobox](src/combobox.rs) | Bind the text with `control`, the list with `popup` and each row with `item`. Draw the rows of `Model::shown` and send every input to `Model::on`. |
| [command](src/command.rs) | Bind the text with `field` and each row with `item`. Keep a `Model` for a list in the page or a `Palette` for a dialog. |
| [trigger_menu](src/trigger_menu.rs) | Pass a bound text editor through `field` and mount the `popup` at the `anchor` while there are rows. Send every input to `Model::on` and write a choice with `Model::insert`. |
| [token_input](src/token_input.rs) | Create a text editor with `editor`, draw its tokens with `look` and read the text and tokens with `value`. |
| [popover](src/popover.rs) | Create an anchored panel with `new` or add hover delays with `with_delays` and poll the popup. |
| [tooltip](src/tooltip.rs) | Share one `Tooltip` across a view’s controls. Wrap each with `trigger`, mount `surface` while `shows` names its key and poll the model. |
| [hover_card](src/hover_card.rs) | Share one `HoverCard` across a view. Wrap each control with `trigger`, mount `surface` while `shows` names its key and poll the model. |
| [slider](src/slider.rs) | Bind the track with `control` and each value with `thumb`, then send both to `Slider::on`. Dragging previews a change and cancelling restores the previous values. |
| [resizable](src/resizable.rs) | Lay out panes with an `Area` and send its events to `Model::on`. A `divider` takes focus and `handle` widens where it can be dragged. |
| [tree](src/tree.rs) | Draw what `Model::rows` returns with `row` and `chevron` inside `surface`, and send every event to `Model::on`. |
| [table](src/table.rs) | Describe the rows and columns in a `Table`. Bind its `root`, `body`, `row`, `cell`, `title` and `sorter`, and order the rows when the callback hears `Change::Sort`. |
| [spans](src/spans.rs) | Describe the tracks and the spans in a `Spans`. Bind its `root`, `view`, `surface` and every `span`, and take each `Change` into your data or return why not. |
| [scroll_area](src/scroll_area.rs) | Keep one `ScrollArea` per viewport. Draw a `bar` and its `thumb` for each axis that `overflows`. |
| [toast](src/toast.rs) | Keep one `Toasts` per window. Draw what `placed` returns with `card` inside `zone` and `region`, and poll the model. |
| [dialog](src/dialog.rs) | Mount a modal surface while open. Use `initial_focus` to choose the first focus target. |
| [drawer](src/drawer.rs) | Mount the `surface` and `backdrop` while open. Bind the handle with `grab` and move the panel by `offset` while it is dragged. |
| [alert_dialog](src/alert_dialog.rs) | Open a modal alert that ignores outside presses. Escape can still dismiss it unless dismissal is disabled. |

## Shared bindings

| Binding | Responsibility |
| --- | --- |
| [field](../leno/src/pattern/field.rs) | Validate values with `Field` and `Form`. Read `Field::shown` to render an error and focus the key returned by `Form::submit`. |
| [label](src/label.rs) | Connect a label and control by key. Pressing the label focuses the control. |
| [listbox](src/listbox.rs) | Bind options, keyboard navigation and active descendants for select or a standalone list. Use `reveal` to scroll to a requested option, or `reveal_headed` in a list with group headings. `Model` runs a standalone list with string keys. |
| [menu](src/menu.rs) | Attach handlers to individual menu parts. See the [lower-level example](examples/dropdown.rs) for processing effects. |
| [meter](src/meter.rs) | Report a measurement and its words from the same `Progress` value. |
| [overlay](src/overlay.rs) | Set one full-window target with `root` and attach custom panels with `mount`. |
| [progress](../leno/src/pattern/progress.rs) | Turn a value and its range into a fraction for the bar and a status. Give your element the `progressbar` role. |
| [popup](src/popup.rs) | Share trigger, surface, title, description, backdrop and close-button behavior across popovers and both dialog types. |

## Background editor

The [background editor](examples/studio/main.rs) also uses [separator](src/separator.rs), which provides oriented boundaries and a decorative variant hidden from assistive technology.

## Attribution

Leno adapts interaction patterns from [UI SDK core](https://github.com/vercel-labs/ui/tree/15e4f4b19f7c0f1efaa51ce092f0d967758267c9/packages/core/src/components). See the [core behavior index](../leno/behaviors.md) for the separate framework-independent APIs.

UI SDK is copyright 2026 Vercel, Inc., licensed under the [Apache License 2.0](LICENSE-ui-sdk).
