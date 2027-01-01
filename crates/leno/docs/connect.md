# Connect

Connect canvas ports by pointer or keyboard using host-defined graph constraints.

## Find an eligible target

Measure ports in screen coordinates. Supply stable keys and a predicate for direction, type or graph constraints. Leno excludes the source port.

```rust
use leno::behavior::connect::{Connect, Effect, Input, Reason, Start};
use leno::behavior::spatial::Direction;

let ports = [
    ("out", [0., 0., 12., 12.]),
    ("busy", [30., 0., 12., 12.]),
    ("free", [60., 0., 12., 12.]),
];
let mut wire = Connect::default();
wire.start("out", Start::Keyboard, &ports, |_, to| *to != "busy");
let right = wire.on(Input::Arrow(Direction::Right));
assert_eq!(right, Effect::Target("free"));
assert_eq!(wire.on(Input::Enter), Effect::Commit {
    from: "out", to: "free", reason: Reason::ConnectKey,
});
assert!(!wire.active());
```

On `Target`, highlight the port and announce its name. Keep focus on the gesture control. Space and Enter can commit. Escape and Tab cancel the draft. Let Tab continue through the UI.

## Keep geometry current

A pointer connection uses `Start::Pointer { id, at }`. Route moves and release with that ID. Snapping uses screen distances, so a zoomed canvas should transform each port before calling `refresh`. Convert the draft endpoint back with `draft.point(|p| view.to_canvas(p))` when drawing the wire in world space.

```rust
use leno::behavior::connect::{Connect, Effect, Start};

let ports = [(1, [0., 0., 8., 8.]), (2, [40., 0., 8., 8.])];
let mut wire = Connect::default();
wire.start(1, Start::Keyboard, &ports, |_, _| true);
let change = wire.refresh(&ports[..1], |_, _| true);
assert!(matches!(change, Effect::Cancel { from: 1, .. }));
assert!(!wire.active());
```

## Draw the link

`Curve::between` bends a link so that it leaves and enters its ports at a right angle. Use `Curve::loose` while there is no target. `bounds` tells whether the link is in view.

```rust
use leno::{Side, behavior::connect::Curve};

let link = Curve::between([0., 0.], Side::Right, [200., 80.], Side::Left);
assert_eq!(link.leave[1], 0.);
assert_eq!(link.enter[1], 80.);
let on_screen = link.map(|[x, y]| [x * 2., y * 2.]);
assert_eq!(on_screen.to, [400., 160.]);
```

## API reference

| API | Responsibility |
| --- | --- |
| `radius` | Configure the snapping distance. |
| `role` | Distinguish source, candidate and current target when painting. |
| `refresh` | Replace measured ports and recompute eligibility. |
| `on_if` | Validate the final edge before inserting it into the graph. |
| `cancel` | Drop the draft when the editor closes. |

Test removal of the source during a drag, rejection after a permission change and a keyboard start with no eligible destination.
