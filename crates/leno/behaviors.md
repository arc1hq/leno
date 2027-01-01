# Shared Rust behaviors

This index maps UI SDK behaviors to Leno's public Rust types. Import the modules from `leno::behavior` unless the path starts with `pattern` or `util`. A behavior can map to several types when the interaction state and the data model have different owners.

## Focus, popups and lists

| UI SDK | Leno | Interaction |
| --- | --- | --- |
| createPopup | [popup_controller::PopupController](src/behavior/popup_controller.rs) | Open, switch triggers, veto dismissal, restore focus and finish exit transitions. |
| createRovingFocus | [roving::RovingFocus](src/behavior/roving/focus.rs) | Choose a tab stop and navigate by orientation, direction and key. |
| createGridFocus | [grid::GridFocus](src/behavior/grid/focus.rs) | Move between cells, including disabled cells to skip and rows awaiting reveal. |
| createFocusRecovery | [focus_recovery::FocusRecovery](src/behavior/focus_recovery.rs) | Recover focus after removal or collapse if the user has not moved elsewhere. |
| createTypeahead | [typeahead::Typeahead](src/behavior/typeahead.rs) | Match a normalized prefix, cycle on repeated letters and reset on timeout. |
| createSelection | [choice::Choice](src/behavior/choice.rs) and [selection::Selection](src/behavior/selection.rs) | Track a range anchor, enforce constraints and let the host reject changes. |
| createListbox | [listbox::Listbox](src/behavior/listbox.rs) | Navigate, highlight, filter, select and reveal rows. |
| createAsyncOptions | [async_options::AsyncOptions](src/behavior/async_options.rs) | Debounce queries, issue page requests, reject stale results and retry failures. |
| createInlineEdit | [inline_edit::InlineEdit](src/behavior/inline_edit.rs) | Edit a draft, commit or cancel, and decide what happens on blur. |
| createPreview | [preview::Preview](src/behavior/preview.rs) | Track a temporary value separately from the committed value. |

Smaller parts of the same popups, lists and gestures have modules of their own.

| UI SDK | Leno | Interaction |
| --- | --- | --- |
| createPopupLayer and createPopupPayload | [popup::Popup](src/behavior/popup.rs) and [handle::Handle](src/behavior/handle.rs) | Share one panel between triggers, each with its own content. |
| initialFocusPlan | [focus::initial](src/behavior/focus.rs) | Choose where focus goes when a popup opens. |
| layers and dismissal | [layer::Layers](src/behavior/layer.rs) | Let Escape and outside presses reach the innermost popup. |
| createHoverIntent and safe-area | [hover::Hover](src/behavior/hover.rs) | Open on a resting pointer, and stay open on the way to the content. |
| popup-hover-presets | [group::Group](src/behavior/group.rs) | Open the next tooltip at once while one is warm. |
| presence | [presence::Presence](src/behavior/presence.rs) | Delay an entry, keep it long enough to read, and wait for the exit. |
| createToastTimers | [auto_close::AutoClose](src/behavior/auto_close.rs) | Close after a delay that hover and focus pause. |
| disclosure | [disclosure::Disclosure](src/behavior/disclosure.rs) | Open and close a section. |
| collection | [collection::Collection](src/behavior/collection.rs) | Keep items in order, and know which can take focus. |
| spatial | [spatial](src/behavior/spatial.rs) | Find the nearest item in a direction. |
| createFilteredListbox | [filter](src/behavior/filter.rs) | Filter grouped options and choose the next highlight. |
| The debounce in createAsyncOptions | [search::Search](src/behavior/search.rs) | Wait for a pause in typing, and keep the last results meanwhile. |
| chips in Combobox | [chips](src/behavior/chips.rs) | Navigate and remove chips from a text field. |

## Text

| UI SDK | Leno | Interaction |
| --- | --- | --- |
| trigger-match, trigger-menu-levels and trigger-menu-select in TriggerMenu | [trigger::Trigger](src/behavior/trigger.rs) | Find a trigger such as `@` before the caret, follow edits, remember dismissed matches and insert the choice. |
| token-input-model and token-input-editing in TokenInput | [token_text::TokenText](src/behavior/token_text.rs) and [token_text::TokenEditor](src/behavior/token_text/editor.rs) | Mix tokens into text, edit them as one piece, and convert to and from plain text. |
| createUndoStack | [util::undo::UndoStack](src/util/undo.rs) | Step through earlier states, with typing grouped and a limit. |

## Collections and direct manipulation

| UI SDK | Leno | Interaction |
| --- | --- | --- |
| createTreeCollection | [tree_collection::TreeCollection](src/behavior/tree_collection.rs) | Derive visible rows, hierarchy and checked states. |
| createReorder | [reorder::Reorder](src/behavior/reorder.rs) | Preview and commit a new list or grid position. |
| createTreeReorder | [tree_reorder::TreeReorder](src/behavior/tree_reorder.rs) | Move a subtree while respecting parent and depth constraints. |
| createTransfer | [transfer::Transfer](src/behavior/transfer.rs) | Propose a move across lists and check acceptance. |
| createAutoScroll | [auto_scroll::AutoScroll](src/behavior/auto_scroll.rs) | Compute per-frame scroll deltas for nested containers during a drag. |
| createMove | [movement::Movement](src/behavior/movement.rs) | Move a bounded item with pointer or keyboard and snap to guides. |
| createResize | [resize::Resize](src/behavior/resize.rs) | Resize from edges and corners with size and aspect limits. |
| bindDrag | [drag::Drag](src/behavior/drag.rs) | Tell a drag from a press and report its distance. |
| bindHold, bindRepeat | [hold::Hold](src/behavior/hold.rs) | Recognize a long press, or repeat while a press lasts. |
| snap-points, projection and machine in Drawer | [snap_points::Stops](src/behavior/snap_points.rs) and [snap_points::SnapDrag](src/behavior/snap_points.rs) | Measure the sizes a panel rests at, and pick one for a drag, flick or key. Drags use [swipe::Swipe](src/behavior/swipe.rs). |
| bindScrollPicker | [wheel_picker::WheelPicker](src/behavior/wheel_picker.rs) | Turn a wheel of options by drag, flick, wheel or key, and settle on an enabled one. |
| createVelocityTracker | [util::velocity::VelocityTracker](src/util/velocity.rs) | Estimate release speed in points per millisecond. The simpler `Velocity::speed` uses points per second. |

## Specialized controls

| UI SDK | Leno | Interaction |
| --- | --- | --- |
| createLasso | [lasso::Lasso](src/behavior/lasso.rs) | Select intersecting items, optionally preserving the existing selection. |
| createCellRange | [cell_range::Selection](src/behavior/cell_range.rs) | Select cells, rows and columns. Convert cell contents to and from tab-separated text. |
| createSwipeActions | [swipe_actions::SwipeActions](src/behavior/swipe_actions.rs) | Reveal an action tray, manage keyboard focus and commit a full swipe. |
| createArea | [area::Area](src/behavior/area.rs) | Control two values with a pointer or keyboard. |
| createSpans | [spans::Spans](src/behavior/spans.rs) | Create, move, resize and stack intervals on tracks. |
| createViewport | [viewport::Viewport](src/behavior/viewport.rs) | Pan, zoom, fit, reveal and map between canvas and screen coordinates. |
| createConnect | [connect::Connect](src/behavior/connect.rs) | Link eligible ports by pointer or keyboard with snapping and cancellation. |

## Patterns

| UI SDK | Leno | Interaction |
| --- | --- | --- |
| Calendar | [pattern::calendar::Calendar](src/pattern/calendar.rs) | Pick one day, several days or a range from a grid of months, within limits. |
| DateInput, TimeInput | [pattern::date_field::DateField](src/pattern/date_field.rs) | Type a date, a time or both one part at a time, and read pasted text. |
| Carousel | [pattern::carousel::Pages](src/pattern/carousel.rs), [Track](src/pattern/carousel.rs) and [Autoplay](src/pattern/carousel.rs) | Divide slides into pages, turn and drag them, and play on until someone takes over. |
| validateFiles, dragStatus, formatFileSize | [pattern::files::Rules](src/pattern/files.rs) | Decide which files a field takes, and say why it refuses the others. |
| ImageCropper | [pattern::image_cropper::Cropper](src/pattern/image_cropper.rs) | Move and resize a frame over an image, zoom below it, and report the crop in the image's own pixels. |
| Pagination | [pattern::pagination::Pages](src/pattern/pagination.rs) | Choose the page numbers to show and where the gaps go. |
| Rating | [pattern::rating::Rating](src/pattern/rating.rs) | Preview and pick a score in whole or half stars. |
| Stepper | [pattern::stepper::Stepper](src/pattern/stepper.rs) | Decide which steps of a task people can go to. |
| createViewport, createLasso, createMove, createResize and createConnect together | [pattern::canvas::Canvas](src/pattern/canvas.rs) | Send each press and key on an infinite surface to exactly one of them. |

The other patterns follow the UI SDK component of the same name: [avatar](src/pattern/avatar.rs), [checkbox](src/pattern/checkbox.rs), [combobox](src/pattern/combobox.rs), [command](src/pattern/command.rs), [dialog](src/pattern/dialog.rs), [field](src/pattern/field.rs), [menu](src/pattern/menu.rs), [menubar](src/pattern/menubar.rs), [progress](src/pattern/progress.rs), [scroll_area](src/pattern/scroll_area.rs), [select](src/pattern/select.rs), [slider](src/pattern/slider.rs), [toast](src/pattern/toast.rs), [tooltip](src/pattern/tooltip.rs) and [tree](src/pattern/tree.rs). Four have another name there: [card](src/pattern/card.rs) is HoverCard, [number](src/pattern/number.rs) is NumberInput, [otp](src/pattern/otp.rs) is OTPInput, and [panes](src/pattern/panes.rs) is Resizable.

## Utilities

| UI SDK | Leno | Use |
| --- | --- | --- |
| parseColor, formatColor, convertColor, contrastRatio, namedColors | [util::color::Color](src/util/color.rs) | Read, convert and write colors, and keep a hue that no longer shows. |
| addDays, addMonths, monthGrid, monthNames and the other date functions | [util::date](src/util/date.rs) | Calendar dates, times, months and their names in any language. |
| fuzzyScore, fuzzyFilter | [util::fuzzy](src/util/fuzzy.rs) | Score and rank text against a query. |
| matchRanges, matchSegments | [util::text_match](src/util/text_match.rs) | Find the matched parts of a label, to highlight them. |
| rubberBand, projectDistance, sectorOf | [util::gesture](src/util/gesture.rs) | Resist a pull past the end, project a release and divide a circle. |

`createUndoStack` and `createVelocityTracker` are in the tables above.

## Not from UI SDK

These modules are our own. Some build on the adapted ones above.

| Leno | Interaction |
| --- | --- |
| [spans::board](src/behavior/spans/board.rs) | Hit testing, keys and announcements for a surface of spans. |
| [pattern::board](src/pattern/board.rs) | Columns of cards to open, select and move. |
| [pattern::composer](src/pattern/composer.rs) | Whether a message can be sent, and what its button does. |
| [pattern::table](src/pattern/table.rs) | The column that orders a table. |
| [pattern::timeline](src/pattern/timeline.rs) | Headings and lines between dated events. |
| [pattern::trigger_menu](src/pattern/trigger_menu.rs) | A trigger and the list of suggestions it opens. |
| [pattern::week](src/pattern/week.rs) | Days side by side, with events that can run over midnight. |
| [util::time](src/util/time.rs) | `Ms`, the time that the host passes in. |

## Host responsibilities

The host supplies event routing, current measurements, hit testing, focus, time, text composition, scrolling, rendering and accessibility announcements. It executes loading and cancellation requests and returns each response with its original request ID. For typeahead, pass a locale-specific normalizer to `key_with` if the default case and accent folding is unsuitable.

These parts of UI SDK stay outside the shared API.

- **Scrolling long content.** The renderers lay out only the rows in view and keep a list at its end (`createVirtualizer`, `createStickToBottom`).
- **Placement and layers.** The bindings place popups, stack them, trap focus and show what is dragged (`position`, `bindLayer`, `bindPersistentLayer`, `bindPanel`, `bindFindable`, `bindDragPreview`, `keepFocus`, `createOverlays`).
- **The device.** The renderer reports the pointer, the window and the on-screen keyboard, and speaks announcements (`createPointerKind`, `bindViewport`, `bindAvoidKeyboard`, `announce`, `inputHints`).
- **Settings and storage.** The app keeps and restores its own values (`createPreference`, `createColorScheme`, `createLocalStorage`, `createSessionStorage`, `createCookieStorage`).
- **App commands.** The app owns its shortcuts, its page history, recalled messages and automation (`shortcuts`, `createHistory`, `createInputHistory`, `createAgent`, `observe`).
- **Images and number formats.** The host encodes the cropped image, and formats numbers for its locale (`image`, `number`).
- **Framework plumbing.** Typed inputs, effects and proposals cover `createChange`, `createCommit`, `createController` and the controllers of single components.

One part of the modules above was left out: TriggerMenu asks for the arguments of a command one by one. Where Drawer hands a drag over to the scroll area inside it, the bindings do that.

## Source

Adapted from [UI SDK core](https://github.com/vercel-labs/ui/tree/15e4f4b19f7c0f1efaa51ce092f0d967758267c9/packages/core), copyright 2026 Vercel, Inc., under the [Apache License 2.0](LICENSE-ui-sdk). Leno translates the interaction logic and test scenarios into Rust, replacing browser listeners, timers and DOM operations with host inputs and effects. This index describes behavior coverage. It does not imply browser API compatibility.
