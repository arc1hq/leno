# Shared Rust behaviors

This index maps 25 UI SDK factories to Leno's public Rust types. Import the modules from `leno::behavior` unless the path starts with `util`. A factory can map to several types when the interaction state and the data model have different owners.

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

## Host responsibilities

The host supplies event routing, current measurements, hit testing, focus, time, text composition, scrolling, rendering and accessibility announcements. It executes loading and cancellation requests and returns each response with its original request ID. For typeahead, pass a locale-specific normalizer to `key_with` if the default case and accent folding is unsuitable.

The following 16 factories stay outside the shared API.

- Browser persistence belongs to web bindings (`createLocalStorage`, `createSessionStorage`, `createCookieStorage`).
- Framework or application code owns `createPreference`, `createColorScheme`, `createPointerKind`, `createOverlays`, `createVirtualizer`, `createStickToBottom`, `createInputHistory` and `createUndoStack`.
- Typed inputs, effects and control-specific proposals cover the roles of `createChange`, `createCommit` and `createController`.
- Automation and page history (`createAgent` and `createHistory`) are separate from widget interactions.

## Source

Adapted from [UI SDK core](https://github.com/vercel-labs/ui/tree/15e4f4b19f7c0f1efaa51ce092f0d967758267c9/packages/core), copyright 2026 Vercel, Inc., under the [Apache License 2.0](LICENSE-ui-sdk). Leno translates the interaction logic and test scenarios into Rust, replacing browser listeners, timers and DOM operations with host inputs and effects. This index describes behavior coverage. It does not imply browser API compatibility.
