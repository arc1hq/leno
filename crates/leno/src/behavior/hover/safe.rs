// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::{Ms, Point, Rect, Side};

const BUFFER: f32 = 1.0;
const EDGE: f32 = 1.0;
const SLOW: f32 = 100.0;

pub fn within(rect: Rect, at: Point) -> bool {
    let [x, y, w, h] = rect;
    w > 0.0 && h > 0.0 && at[0] >= x && at[0] <= x + w && at[1] >= y && at[1] <= y + h
}

pub fn holds(from: Point, at: Point, submenu: Rect) -> bool {
    let [x, y, w, h] = submenu;
    if w <= 0.0 || h <= 0.0 || within(submenu, at) {
        return true;
    }
    let edge = if x >= from[0] { x } else { x + w };
    inside([from, [edge, y - BUFFER], [edge, y + h + BUFFER]], at)
}

pub fn trough(side: Side, trigger: Rect, popup: Rect, at: Point) -> bool {
    let narrow_x = if popup[2] > trigger[2] {
        trigger
    } else {
        popup
    };
    let narrow_y = if popup[3] > trigger[3] {
        trigger
    } else {
        popup
    };
    let (left, right) = (narrow_x[0], narrow_x[0] + narrow_x[2]);
    let (top, bottom) = (narrow_y[1], narrow_y[1] + narrow_y[3]);
    let between = |a: f32, b: f32, v: f32| v >= a.min(b) && v <= a.max(b);
    match side {
        Side::Bottom => {
            between(left, right, at[0])
                && between(popup[1] + EDGE, trigger[1] + trigger[3] - EDGE, at[1])
        }
        Side::Top => {
            between(left, right, at[0])
                && between(trigger[1] + EDGE, popup[1] + popup[3] - EDGE, at[1])
        }
        Side::Right => {
            between(top, bottom, at[1])
                && between(trigger[0] + trigger[2] - EDGE, popup[0] + EDGE, at[0])
        }
        Side::Left => {
            between(top, bottom, at[1])
                && between(popup[0] + popup[2] - EDGE, trigger[0] + EDGE, at[0])
        }
    }
}

pub fn behind(side: Side, trigger: Rect, at: Point) -> bool {
    let [x, y, w, h] = trigger;
    match side {
        Side::Bottom => at[1] <= y + EDGE,
        Side::Top => at[1] >= y + h - EDGE,
        Side::Right => at[0] <= x + EDGE,
        Side::Left => at[0] >= x + w - EDGE,
    }
}

pub fn toward(side: Side, from: Point, at: Point, popup: Rect) -> bool {
    let [left, top, width, height] = popup;
    if width <= 0.0 || height <= 0.0 || within(popup, at) {
        return true;
    }
    let (right, bottom) = (left + width, top + height);
    let edge = match side {
        Side::Bottom => [[left - BUFFER, top], [right + BUFFER, top]],
        Side::Top => [[left - BUFFER, bottom], [right + BUFFER, bottom]],
        Side::Right => [[left, top - BUFFER], [left, bottom + BUFFER]],
        Side::Left => [[right, top - BUFFER], [right, bottom + BUFFER]],
    };
    inside([from, edge[0], edge[1]], at)
}

pub fn slow((from, then): (Point, Ms), at: Point, now: Ms) -> bool {
    let elapsed = now.since(then);
    if elapsed == Ms::ZERO {
        return false;
    }
    let moved = (at[0] - from[0]).hypot(at[1] - from[1]);
    f64::from(moved) < f64::from(SLOW) * elapsed.as_secs()
}

fn inside([a, b, c]: [Point; 3], at: Point) -> bool {
    let side = |p: Point, q: Point| (q[0] - p[0]) * (at[1] - p[1]) - (q[1] - p[1]) * (at[0] - p[0]);
    let (ab, bc, ca) = (side(a, b), side(b, c), side(c, a));
    let below = ab < 0.0 || bc < 0.0 || ca < 0.0;
    let above = ab > 0.0 || bc > 0.0 || ca > 0.0;
    !(below && above)
}

#[cfg(test)]
mod tests;
