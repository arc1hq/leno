# Spatial navigation

Find the next tile in a given direction using measured screen positions.

## Pick a neighbor

Use `nearest_in_direction` for arrows or `nearest` for a direction vector. Keep keys aligned with `[x, y, width, height]` rectangles. The result indexes the candidate slice.

```rust
use leno::behavior::spatial::{Direction, nearest_in_direction};

let origin = [0., 0., 40., 40.];
let names = ["next shelf", "same shelf", "above"];
let tiles = [
    [18., 60., 40., 40.],
    [110., 0., 40., 40.],
    [0., -70., 40., 40.],
];
let next = nearest_in_direction(origin, &tiles, Direction::Right);
assert_eq!(next.map(|i| names[i]), Some("same shelf"));
assert_eq!(nearest_in_direction(origin, &tiles, Direction::Left), None);
```

Only centers ahead qualify. Candidates within 45 degrees take priority. Within each set, minimize forward distance plus twice the sideways distance. Ties favor the first candidate.

## Navigate diagonally

This gamepad vector points diagonally down and right. Pass the destination key to a roving group to reveal an unmounted tile.

```rust
use leno::behavior::roving::{Effect, Item, RovingFocus};
use leno::behavior::spatial::nearest;

let origin = [0., 0., 20., 20.];
let targets = [[0., 40., 20., 20.], [40., 40., 20., 20.]];
let keys = ["below", "corner"];
assert_eq!(nearest(origin, &targets, [0., 0.]), None);

let index = nearest(origin, &targets, [1., 1.]).unwrap();
let mut group = RovingFocus::default();
group.bind(Item::new("start", 1));
group.after_bind(None);
group.focused(&1);
assert_eq!(
    group.focus(Some(keys[index]), Some(&1)),
    Some(Effect::Reveal("corner")),
);
group.bind(Item::new("corner", 2));
let update = group.after_bind(Some(&1));
assert_eq!(update.effect, Some(Effect::Focus(2)));
```

Use a dead zone so a resting stick cannot accidentally request a move. Each nonzero vector supplies a direction. Scaling the vector by a positive factor preserves the ranking.

## Handle edges and layout changes

In `RovingFocus::keydown_with`, map the candidate index to its key. With no candidate, return `None` to pass the key through or the current key to consume it. Preserve physical directions in right-to-left layouts when Right should move right.

Refresh measurements after scrolling, resizing or rearranging tiles. Omit hidden or unmeasured targets. For a virtual table where an entire row can be missing, `GridFocus` can use logical coordinates and request a reveal.

| API | Input and result |
| --- | --- |
| `Direction` | The same `Arrow` type used by `roving`. |
| `nearest_in_direction` | Takes the origin, candidate boxes and an arrow. Returns the winning index if one exists. |
| `nearest` | Takes a vector, for example `[0., 1.]` for down. A zero vector has no forward candidates. |
