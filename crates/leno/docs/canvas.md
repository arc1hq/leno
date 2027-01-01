# Canvas

Arrange, resize and link items on an infinite surface. One state machine joins [`viewport`](crate::behavior::viewport), [`lasso`](crate::behavior::lasso), [`movement`](crate::behavior::movement), [`resize`](crate::behavior::resize) and [`connect`](crate::behavior::connect), and sends each press to exactly one of them.

## Describe the scene

Give every item a stable key, a name that people hear, and a rectangle in canvas coordinates. Add ports to link an item and limits to resize it. The host keeps the items and the links.

```rust
use leno::{Side, pattern::canvas::{Canvas, Input, Item, Limits, Port, Scene, Target}};

let items = [
    Item::<&str>::new("source", "Source", [0., 0., 120., 60.])
        .port(Port::new("out", "output", Side::Right)),
    Item::new("sink", "Sink", [240., 0., 120., 60.])
        .port(Port::new("in", "input", Side::Left))
        .resizable(Limits::default()),
];
let scene = Scene { items: &items, joins: &|from, to| from.item != to.item };
let mut canvas = Canvas::new();
canvas.on(Input::Surface([0., 0., 640., 360.]), &scene);

assert_eq!(canvas.target([60., 30.], false, &items), Target::Item("source"));
assert!(matches!(canvas.target([120., 30.], false, &items), Target::Port(_)));
assert_eq!(canvas.target([180., 200.], false, &items), Target::Surface);
```

## Where a press goes

| Press on | Result |
| --- | --- |
| Anything, with Space or the middle button | Pan |
| A handle of the one selected item | Resize |
| A port | Link |
| An item | Select and move, with everything else that is selected |
| The empty surface | Lasso, or pan with a finger |

Handles are in front, then items from front to back. Leave out a press that a control inside an item took, such as a text field. While a pointer holds something, wheels and keys wait, except Escape.

An item, a handle, a link or a lasso held near an edge moves the view. While [`Canvas::pulls`], draw frames and send [`Input::Pull`] with each, also when the pointer rests.

## Apply what people did

A selection and a view are already in place when they arrive. Everything else is a proposal: change your data to accept it, or do nothing to refuse. Speak [`Reply::say`] once every proposal was accepted.

The view follows an item that Alt and an arrow moved, but only after you moved it. Ask [`Canvas::follows`] with the items of each render, and send [`Input::Follow`] when it says so.

```rust
use leno::pattern::canvas::{Arrow, Canvas, Change, Input, Item, Key, Modifiers, Scene};

let mut items = [Item::<u8>::new(1, "Note", [0., 0., 120., 60.])];
let mut canvas = Canvas::new();
canvas.select([1]);
let keys = [(Key::Enter, false), (Key::Arrow(Arrow::Right), true), (Key::Enter, false)];
for (key, shift) in keys {
    let scene = Scene { items: &items, joins: &|_, _| false };
    let modifiers = Modifiers { shift, ..Modifiers::default() };
    let reply = canvas.on(Input::Key(key, modifiers), &scene);
    for change in reply.changes {
        if let Change::Move(moved) = change {
            let [x, y] = moved[0].1;
            items[0].rect[0] = x;
            items[0].rect[1] = y;
        }
    }
}
assert_eq!(items[0].rect, [10., 0., 120., 60.]);
```

## Keyboard

The surface is one Tab stop. Send its keys only while the surface itself has the keyboard, so that a field inside an item keeps its own.

| Key | Action |
| --- | --- |
| Arrows | Select the nearest item that way. Shift adds it |
| Alt and arrows | Move the selection at once. Shift goes further |
| Enter | Move with the arrows. Enter keeps the place, Escape puts it back |
| Shift and Enter | Resize with the arrows |
| C | Link from a port. C takes the next port, arrows choose a target, Enter links |
| Delete, Backspace | Delete the selection |
| Command or Control and A | Select everything |
| Escape | Clear the selection |
| Space and arrows, Page Up, Page Down | Pan. Shift pages sideways |
| +, -, 0, 1 | Zoom in, zoom out, 100%, fit everything |

## Draw it

| Read | Use |
| --- | --- |
| `visible` | The items to draw, back to front |
| `rect`, `point`, `curve` | Where an item, a port and a link are now, in canvas coordinates |
| `frame`, `place` | The same on the surface, in screen units |
| `lasso`, `guides`, `wire` | What a gesture shows |
| `is_selected`, `resizing`, `role` | Which items and ports to mark |
| `dots`, `percent`, `cursor` | The background, the zoom and the pointer |

Call `sync` with the items of each render. It forgets keys that are gone and ends a gesture that lost its item.
