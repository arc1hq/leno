# Listbox

Navigate and reveal options while managing selection and keyboard focus separately.

## Move between options

Build a `Collection` in display order. Send each input to `update` once. A move reports the highlighted key, position, optional focus request and effects. Disabled rows retain their positions but cannot activate.

```rust
use leno::behavior::{
    collection::{Collection, Item},
    listbox::{Effect, FocusTarget, Highlight, Input, Listbox, Reveal},
    roving::Nav,
};

let rows = Collection::from_iter([
    Item::new("links"),
    Item::new("settings").enabled(false),
    Item::new("work"),
]);
let mut list = Listbox::stopping();
let first = list.update(Input::Nav(Nav::Next), &rows);
assert_eq!(first.focus, Some(FocusTarget::Option("links")));
assert_eq!(first.effects, [Effect::Reveal(Reveal::Start)]);

let moved = list.update(Input::Nav(Nav::Next), &rows);
assert_eq!(moved.highlight, Highlight::At { key: "work", index: 2 });
assert!(moved.end_reached);
assert_eq!(list.update(Input::Activate, &rows).effects,
           [Effect::Activate("work")]);
```

`Reveal::Head` includes the group heading. `Reveal::Row` targets only the option. Honor repeat requests because scrolling can hide the active row. Arrows wrap with `looping` and clamp with `stopping`. Page keys move up to ten reachable rows without wrapping.

## Keep focus in a search field

Use `Focus::Virtual` to keep focus in a combobox editor. Its active descendant must reference a mounted option.

```rust
use leno::behavior::{
    filter::{Item, Row},
    listbox::{Event, Filter, Focus, Input, Listbox},
    roving::Nav,
};

let source = [
    Row::Item(Item::new(5, "Grid")),
    Row::Item(Item::new(9, "List view")),
];
let mut list = Listbox::looping().with_focus(Focus::Virtual);
let all = Filter::Off.apply(&source, "").collection();
let moved = list.update(Input::Nav(Nav::First), &all);
assert_eq!(moved.focus, None);
assert_eq!(list.active_descendant(&all), Some(&5));

let visible = Filter::Contains.apply(&source, "list").collection();
list.update(Event::RowsChanged, &visible);
assert_eq!(list.active_descendant(&visible), None);
assert!(list.update(Input::Activate, &visible).effects.is_empty());
```

Use `Focus::navigation` to translate keys. In virtual mode, Home, End and printable text stay with the editor. For a focused list, send printable keys to `Input::Type` and Space to `Input::Space`. Share one monotonic clock with the typeahead session.

## Choose when to select

`select` combines navigation and a proposed `Choice` change. By default, single selection follows the highlight and multiple selection waits for activation. Override this with an activation policy. Rejecting a choice can leave the highlight on the attempted row.

```rust
use leno::behavior::{
    choice::Choice,
    collection::{Collection, Item},
    listbox::{Input, Listbox, Policy},
    roving::{Modifiers, Nav},
};

let rows = Collection::from_iter([Item::new(1), Item::new(2)]);
let mut list = Listbox::stopping();
let mut choice = Choice::single(Some(1));
let update = list.select(
    Input::Nav(Nav::Last), &rows, &mut choice,
    Policy::default(), Modifiers::default(), |_| false,
);
assert!(!update.selection_changed);
assert_eq!(choice.value(), &[1]);
assert_eq!(list.lit(&rows), Some(&2));
```

## Handle changing rows

Use `Event::Place` to request the first or last option before results arrive. Send `RowsChanged` after rebuilding. Honor `FocusTarget::ListIfLost` only if no other control took focus. On keyboard movement, call `Pointer::still` to prevent a stationary pointer reclaiming the highlight as rows scroll.

## Reorder an open Select

Select addresses options by index. Keep parallel stable keys and pass both old and new key orders plus the new list to `Select::reconcile` before rendering or processing another event.

```rust
use leno::behavior::{choice::Mode, listbox};
use leno::pattern::select::{Act, Input, Item, List, Opened, Select};
use leno::Ms;

let links = Item { label: "Links", enabled: true, chosen: true };
let work = Item { label: "Work", enabled: true, chosen: false };
let rows = List { items: &[links, work], mode: Mode::Single, read_only: false };
let mut select = Select::opened(rows, Opened::First);
let sorted = List { items: &[work, links], ..rows };
assert_eq!(select.reconcile(&[17, 42], &[42, 17], sorted), Some(1));

let enter = Input::List(listbox::Input::Activate);
assert_eq!(select.on(enter, sorted, Ms(10)), Act::Choose { at: 1, close: true });
```

Reconciliation preserves the app’s chosen value. A missing, disabled or duplicate highlighted key clears the highlight and blocks Enter until navigation resumes. Resolve `Act::Choose` against the current frame’s keys and discard queued presses from older orders.

## API

| API | Responsibility |
| --- | --- |
| `on` | Return reveal and activation effects for a host that already handles focus |
| `update` | Also report highlight changes, focus and reaching the last enabled option |
| `select` | Also apply a selection policy and an acceptance callback |
| `lit`, `active_descendant` | Resolve the visible highlight and the virtual focus target |
| `Filtered::ranked` | Supply custom scores. Zero excludes the item |
| `Filtered::select_all`, `toggle_all` | Inspect and update a filtered selection or group |
