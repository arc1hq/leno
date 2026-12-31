// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::{Point, Rect, Side};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementSide {
    Physical(Side),
    Start,
    End,
}

impl PlacementSide {
    pub fn physical(self, rtl: bool) -> Side {
        match self {
            Self::Physical(side) => side,
            Self::Start if rtl => Side::Right,
            Self::End if !rtl => Side::Right,
            Self::Start | Self::End => Side::Left,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub side: PlacementSide,
    pub align: Align,
    pub side_offset: f32,
    pub align_offset: f32,
    pub collision_padding: f32,
    pub arrow_padding: f32,
    pub rtl: bool,
    pub inside: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            side: PlacementSide::Physical(Side::Bottom),
            align: Align::Start,
            side_offset: 4.0,
            align_offset: 0.0,
            collision_padding: 8.0,
            arrow_padding: 6.0,
            rtl: false,
            inside: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub rect: Rect,
    pub side: Side,
    pub align: Align,
    pub available: Point,
    pub inside: bool,
    pub origin: Point,
    pub arrow_offset: f32,
}

fn bound(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max.max(min))
}

fn across(side: Side) -> usize {
    usize::from(matches!(side, Side::Left | Side::Right))
}

pub fn arrow_offset(anchor: Rect, popup: Rect, side: Side, padding: f32) -> f32 {
    let axis = across(side);
    let center = anchor[axis] + anchor[axis + 2] / 2.0 - popup[axis];
    bound(center, padding, popup[axis + 2] - padding).round()
}

impl Position {
    pub fn place(self, anchor: Rect, dimensions: Point, viewport: Rect) -> Placement {
        let preferred = self.side.physical(self.rtl);
        let cross = across(preferred);
        let main = 1 - cross;
        let start = |i: usize| viewport[i] + self.collision_padding;
        let end = |i: usize| viewport[i] + viewport[i + 2] - self.collision_padding;
        let far = |i: usize| anchor[i] + anchor[i + 2];
        let before = anchor[main] - self.side_offset - start(main);
        let after = end(main) - far(main) - self.side_offset;
        let forward = matches!(preferred, Side::Bottom | Side::Right);
        let flip = if forward {
            after < dimensions[main] && before > after
        } else {
            before < dimensions[main] && after > before
        };
        let forward = forward != flip;
        let side = match (main, forward) {
            (0, true) => Side::Right,
            (0, false) => Side::Left,
            (_, true) => Side::Bottom,
            (_, false) => Side::Top,
        };
        let room = if forward { after } else { before };
        let inside = room < dimensions[main]
            && dimensions[main] > 0.0
            && (self.inside || anchor[main + 2] >= dimensions[main]);
        let mut available = [0.0; 2];
        available[cross] = (end(cross) - start(cross)).max(0.0);
        available[main] = if inside {
            end(main) - start(main)
        } else {
            room
        }
        .max(0.0);
        let mut point = [0.0; 2];
        let mut origin = [0.0; 2];
        let edge = if forward { far(main) } else { anchor[main] };
        point[main] = if forward {
            edge + self.side_offset
        } else {
            edge - dimensions[main] - self.side_offset
        };
        if inside {
            point[main] = bound(
                bound(point[main], start(main), end(main) - dimensions[main]),
                anchor[main],
                far(main) - dimensions[main],
            );
            origin[main] = if forward { 0.0 } else { dimensions[main] };
        } else {
            origin[main] = edge - point[main];
        }
        let reverse = self.rtl && cross == 0;
        let fraction = match self.align {
            Align::Center => 0.5,
            Align::Start if reverse => 1.0,
            Align::End if !reverse => 1.0,
            Align::Start | Align::End => 0.0,
        };
        let aligned = anchor[cross] + anchor[cross + 2] * fraction;
        let offset = if fraction > 0.5 {
            -self.align_offset
        } else {
            self.align_offset
        };
        let ideal = aligned - dimensions[cross] * fraction + offset;
        let max = (end(cross) - dimensions[cross]).max(start(cross));
        point[cross] = if (start(cross)..=max).contains(&ideal) {
            ideal
        } else {
            bound(
                bound(ideal, start(cross), max),
                anchor[cross] - dimensions[cross],
                far(cross),
            )
        };
        origin[cross] = aligned - point[cross];
        let rect = [point[0], point[1], dimensions[0], dimensions[1]];
        Placement {
            rect,
            side,
            align: self.align,
            available,
            inside,
            origin,
            arrow_offset: arrow_offset(anchor, rect, side, self.arrow_padding),
        }
    }
}

pub fn point_anchor([x, y]: Point) -> Rect {
    [x, y, 0.0, 0.0]
}

pub fn on_scrollbar(point: Point, inner_border: Rect, client: Rect) -> bool {
    let inside =
        |[x, y, w, h]: Rect| (x..x + w).contains(&point[0]) && (y..y + h).contains(&point[1]);
    inside(inner_border) && !inside(client)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxTransform {
    pub origin: Point,
    pub matrix: [[f32; 3]; 3],
}

impl Default for BoxTransform {
    fn default() -> Self {
        Self {
            origin: [0.0; 2],
            matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }
}

impl BoxTransform {
    pub fn untransformed(self, rect: Rect, dimensions: Point, exact: [bool; 2]) -> (Point, Point) {
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for [x, y] in [
            [0.0, 0.0],
            [dimensions[0], 0.0],
            [0.0, dimensions[1]],
            dimensions,
        ] {
            let [px, py, depth] = self
                .matrix
                .map(|[a, b, c]| a * (x - self.origin[0]) + b * (y - self.origin[1]) + c);
            let divisor = if depth == 0.0 { 1.0 } else { depth };
            for (axis, projected) in [px, py].into_iter().enumerate() {
                let value = self.origin[axis] + projected / divisor;
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
        let mut scale = [1.0; 2];
        let mut point = [rect[0], rect[1]];
        for axis in 0..2 {
            let whole = max[axis] - min[axis];
            let threshold = if exact[axis] { 0.05 } else { 1.0 };
            if whole > 0.01 && (rect[axis + 2] - whole).abs() >= threshold {
                scale[axis] = rect[axis + 2] / whole;
            }
            point[axis] -= scale[axis] * min[axis];
        }
        (point, scale)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bridge(Vec<Point>);

fn cross(a: Point, b: Point, c: Point) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

impl Bridge {
    pub fn new(trigger: Rect, popup: Rect, padding: f32) -> Self {
        let mut points = Vec::with_capacity(8);
        for [x, y, w, h] in [trigger, popup] {
            for left in [x - padding, x + w + padding] {
                for top in [y - padding, y + h + padding] {
                    points.push([left, top]);
                }
            }
        }
        points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        points.dedup();
        let mut hull = Vec::with_capacity(8);
        for _ in 0..2 {
            let base = hull.len();
            for &point in &points {
                while hull.len() >= base + 2
                    && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
                {
                    hull.pop();
                }
                hull.push(point);
            }
            if points.len() > 1 {
                hull.pop();
            }
            points.reverse();
        }
        Self(hull)
    }

    pub fn contains(&self, point: Point) -> bool {
        if let [a, b] = self.0.as_slice() {
            return cross(*a, *b, point) == 0.0
                && (0..2).all(|i| (a[i].min(b[i])..=a[i].max(b[i])).contains(&point[i]));
        }
        self.0
            .iter()
            .zip(self.0.iter().cycle().skip(1))
            .all(|(&from, &to)| cross(from, to, point) >= 0.0)
    }
}
