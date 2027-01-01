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
| [date_field](src/date_field.rs) | Keep a `Model` for a date, a time or both, typed one part at a time. Draw its `pieces` with a `DateField` that binds each `segment`, the `control` and the box. Use `pair` for a start and an end. |
| [calendar](src/calendar.rs) | Build the same `Options` to draw a `Model` with `parts` and to pass it each `Input`. Put the weeks of every month inside one `grid`. The model holds the `Value`. |
| [file_input](src/file_input.rs) | Call `FileInput::bind` in the view with your rules and the keys of your files. Bind the drop `area`, the `choose` button and each `item`. Your app keeps and uploads the files. |
| [composer](src/composer.rs) | Call `Composer::bind` in the view and bind its `text`, `files` and `action`. Return from `on_send` whether you take the message. The text clears only then. |
| [inline_edit](src/inline_edit.rs) | Share one `InlineEdit` across a list. Bind each text with `display`, put a `field` in its place while `is_editing`, and store the `Save` that `on` returns. |
| [tabs](src/tabs.rs) | Pair a tab list with its selected panel. Choose automatic activation or wait for an explicit press. |
| [disclosure](src/disclosure.rs) | Bind a `trigger` and mount its `panel` while open. Use `Disclosures` for a list with one or many open items. |
| [pagination](src/pagination.rs) | Build `Pages` from your page and the count. Bind the landmark with `root`, each number with `page` and the two ends with `turn`. |
| [stepper](src/stepper.rs) | Build a `Stepper` from your steps and the current one. Bind the `list`, each `item` and the `button` in it, and check the current step before you accept another. |
| [carousel](src/carousel.rs) | Call `Carousel::bind` in the view and bind its `region`, `viewport` and buttons. Your app owns the page and can refuse a turn. Poll it, or the slides don’t move. |
| [dropdown](src/dropdown.rs) | Render an action menu with `Dropdown::view` or attach a context menu with `Dropdown::context`. The callback receives the path of row indices. |
| [menubar](src/menubar.rs) | Pass the triggers and rows of every menu to `Menubar::view`. The callback receives the menu and the path of row indices, and your state keeps the checks. |
| [toolbar](src/toolbar.rs) | Wrap buttons and toggles in `toolbar` to share one Tab stop, and name the ones that belong together with `group`. |
| [select](src/select.rs) | Keep focus on the trigger, mount the list while open and send events to `Select::on`. |
| [combobox](src/combobox.rs) | Bind the text with `control`, the list with `popup` and each row with `item`. Draw the rows of `Model::shown` and send every input to `Model::on`. |
| [command](src/command.rs) | Bind the text with `field` and each row with `item`. Keep a `Model` for a list in the page or a `Palette` for a dialog. |
| [async_options](src/async_options.rs) | Load the options of a combobox or command. Pass an `AsyncOptions` to the model’s `poll`, send `RowsChanged` when it returns true, and give `set_waker` the waker from `AppSpec::setup`. |
| [trigger_menu](src/trigger_menu.rs) | Pass a bound text editor through `field` and mount the `popup` at the `anchor` while there are rows. Send every input to `Model::on` and write a choice with `Model::insert`. |
| [token_input](src/token_input.rs) | Create a text editor with `editor`, draw its tokens with `look` and read the text and tokens with `value`. |
| [popover](src/popover.rs) | Create an anchored panel with `new` or add hover delays with `with_delays` and poll the popup. |
| [tooltip](src/tooltip.rs) | Share one `Tooltip` across a view’s controls. Wrap each with `trigger`, mount `surface` while `shows` names its key and poll the model. |
| [hover_card](src/hover_card.rs) | Share one `HoverCard` across a view. Wrap each control with `trigger`, mount `surface` while `shows` names its key and poll the model. |
| [slider](src/slider.rs) | Bind the track with `control` and each value with `thumb`, then send both to `Slider::on`. Dragging previews a change and cancelling restores the previous values. |
| [area](src/area.rs) | Bind a surface with `control` and one `thumb` that moves on two axes, then send both to `Area::on`. Give `thumb` a text that says both numbers. |
| [rating](src/rating.rs) | Bind a row of stars with `control` and draw each by `fill`. Send every input to `Rating::on` and save the score it returns. |
| [wheel_picker](src/wheel_picker.rs) | Keep one `WheelPicker` for each wheel, bind it with `control` and send its events to `WheelPicker::on`. Put wheels that belong together in a `group`. |
| [image_cropper](src/image_cropper.rs) | Bind the surface with `Area::surface`, and draw the image and the frame where `Area::shown` says. Apply the crop that `Model::on` proposes, or drop it to refuse. |
| [resizable](src/resizable.rs) | Lay out panes with an `Area` and send its events to `Model::on`. A `divider` takes focus and `handle` widens where it can be dragged. |
| [tree](src/tree.rs) | Draw what `Model::rows` returns with `row` and `chevron` inside `surface`, and send every event to `Model::on`. Bind a `Reorder` too to let people move the rows. |
| [table](src/table.rs) | Describe the rows and columns in a `Table`. Bind its `root`, `body`, `row`, `cell`, `title` and `sorter`, and order the rows when the callback hears `Change::Sort`. |
| [timeline](src/timeline.rs) | Bind the `list`, each `event` with its time in words, and a `heading` above events that share it. |
| [reorder](src/reorder.rs) | Describe a list or grid in a `List`. Bind its `surface`, `body` and each `row`, which drags by a `handle` or as a `whole`. Apply each `Change` with `sort_to`. |
| [transfer](src/transfer.rs) | Move cards between columns. Bind what `Model::layout` returns, save each `Event::Move` and poll the model, so that an unsaved move goes back. |
| [swipe_actions](src/swipe_actions.rs) | Draw rows that slide aside to show buttons with `list`, and say in a `Host` what an action does. Poll the model, as some trackpads don’t tell when the fingers lift. |
| [spans](src/spans.rs) | Describe the tracks and the spans in a `Spans`. Bind its `root`, `view`, `surface` and every `span`, and take each `Change` into your data or return why not. |
| [canvas](src/canvas.rs) | Bind an infinite surface with `Area::surface` and put the visible items in its `world`. Apply each change that `Model::on` proposes, or drop it to refuse. Draw handles and ports without binding them. |
| [scroll_area](src/scroll_area.rs) | Keep one `ScrollArea` per viewport. Draw a `bar` and its `thumb` for each axis that `overflows`. |
| [toast](src/toast.rs) | Keep one `Toasts` per window. Draw what `placed` returns with `card` inside `zone` and `region`, and poll the model. |
| [dialog](src/dialog.rs) | Mount a modal surface while open. Use `initial_focus` to choose the first focus target. |
| [drawer](src/drawer.rs) | Mount the `surface` and `backdrop` while open. Bind the handle with `grab` and move the panel by `offset` while it is dragged. For several sizes, call `set_snaps` in every view, bind a `snap_handle` and follow `size`. |
| [alert_dialog](src/alert_dialog.rs) | Open a modal alert that ignores outside presses. Escape can still dismiss it unless dismissal is disabled. |

## Shared bindings

| Binding | Responsibility |
| --- | --- |
| [color](../leno/src/util/color.rs) | Hold a color that keeps its hue, read and write it as CSS text, and measure contrast. |
| [connect](src/connect.rs) | Let people link ports by dragging or with the keyboard. Bind the area with `surface` and each `port`, draw the `wire`, and make the link that `Model::on` returns. |
| [field](../leno/src/pattern/field.rs) | Validate values with `Field` and `Form`. Read `Field::shown` to render an error and focus the key returned by `Form::submit`. |
| [label](src/label.rs) | Connect a label and control by key. Pressing the label focuses the control. |
| [lasso](src/lasso.rs) | Select what a drawn box touches. Bind the `surface`, draw the `rect` and store the keys that `Model::on` returns. Offer another way for the keyboard. |
| [listbox](src/listbox.rs) | Bind options, keyboard navigation and active descendants for select or a standalone list. Use `reveal` to scroll to a requested option, or `reveal_headed` in a list with group headings. `Model` runs a standalone list with string keys. |
| [menu](src/menu.rs) | Attach handlers to individual menu parts. See the [lower-level example](examples/dropdown.rs) for processing effects. |
| [meter](src/meter.rs) | Report a measurement and its words from the same `Progress` value. |
| [movement](src/movement.rs) | Move items by dragging or with the arrow keys. Bind each with `Area::item`, draw it at `Model::rect`, and store the positions that `Model::on` proposes. |
| [overlay](src/overlay.rs) | Set one full-window target with `root` and attach custom panels with `mount`. |
| [progress](../leno/src/pattern/progress.rs) | Turn a value and its range into a fraction for the bar and a status. Give your element the `progressbar` role. |
| [popup](src/popup.rs) | Share trigger, surface, title, description, backdrop and close-button behavior across popovers and both dialog types. |
| [resize](src/resize.rs) | Resize a box by its edges and corners. Bind each `Area::handle`, draw the box at `Model::rect`, and store the change that `Model::on` proposes. |
| [viewport](src/viewport.rs) | Pan and zoom a surface. Bind it with `surface`, and put a `world` in it with everything that moves. |
| [week](../leno/src/pattern/week.rs) | Turn days and events into the sheets and spans of [spans](src/spans.rs), and its changes back into times. |

## Background editor

The [background editor](examples/studio/main.rs) also uses [separator](src/separator.rs), which provides oriented boundaries and a decorative variant hidden from assistive technology.

## Attribution

Leno adapts interaction patterns from [UI SDK core](https://github.com/vercel-labs/ui/tree/15e4f4b19f7c0f1efaa51ce092f0d967758267c9/packages/core/src/components). See the [core behavior index](../leno/behaviors.md) for the separate framework-independent APIs.

UI SDK is copyright 2026 Vercel, Inc., licensed under the [Apache License 2.0](LICENSE-ui-sdk).
