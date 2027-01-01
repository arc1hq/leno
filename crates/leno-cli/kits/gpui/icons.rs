// SPDX-License-Identifier: MIT-0 AND MIT
//
// The glyphs come from Phosphor Icons, under this license:
//
// MIT License
//
// Copyright (c) 2023 Phosphor Icons
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Phosphor glyphs, drawn as strokes on their 256-unit grid.

use std::f32::consts::TAU;

use gpui::{
    App, Bounds, Hsla, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, StrokeOptions, Window,
    canvas, point, prelude::*, px,
};

const GRID: f32 = 256.;
const STROKE: f32 = 16.;

type Spot = (f32, f32);
type Line = &'static [Spot];

struct Circle {
    middle: Spot,
    radius: f32,
}

/// One part of a curved outline.
enum Step {
    From(Spot),
    Line(Spot),
    /// Two control points and the end.
    Curve(Spot, Spot, Spot),
    /// A radius, whether it turns clockwise, and the end.
    Arc(f32, bool, Spot),
}

pub(crate) struct Icon {
    circle: Option<Circle>,
    lines: &'static [Line],
    curves: &'static [Step],
}

const RING: Option<Circle> = Some(Circle {
    middle: (128., 128.),
    radius: 96.,
});

pub(crate) const CHECK_CIRCLE: Icon = Icon {
    circle: RING,
    lines: &[&[(88., 136.), (112., 160.), (168., 104.)]],
    curves: &[],
};

pub(crate) const X_CIRCLE: Icon = Icon {
    circle: RING,
    lines: &[&[(160., 96.), (96., 160.)], &[(96., 96.), (160., 160.)]],
    curves: &[],
};

pub(crate) const X: Icon = Icon {
    circle: None,
    lines: &[&[(200., 56.), (56., 200.)], &[(200., 200.), (56., 56.)]],
    curves: &[],
};

pub(crate) const CARET_DOWN: Icon = Icon {
    circle: None,
    lines: &[&[(208., 96.), (128., 176.), (48., 96.)]],
    curves: &[],
};

pub(crate) const PLUS: Icon = Icon {
    circle: None,
    lines: &[&[(40., 128.), (216., 128.)], &[(128., 40.), (128., 216.)]],
    curves: &[],
};

pub(crate) const MINUS: Icon = Icon {
    circle: None,
    lines: &[&[(40., 128.), (216., 128.)]],
    curves: &[],
};

pub(crate) const MAGNIFIER: Icon = Icon {
    circle: Some(Circle {
        middle: (112., 112.),
        radius: 80.,
    }),
    lines: &[&[(168.57, 168.57), (224., 224.)]],
    curves: &[],
};

pub(crate) const EYE: Icon = Icon {
    circle: Some(Circle {
        middle: (128., 128.),
        radius: 40.,
    }),
    lines: &[],
    curves: &[
        Step::From((128., 56.)),
        Step::Curve((48., 56.), (16., 128.), (16., 128.)),
        Step::Curve((16., 128.), (48., 200.), (128., 200.)),
        Step::Curve((208., 200.), (240., 128.), (240., 128.)),
        Step::Curve((240., 128.), (208., 56.), (128., 56.)),
    ],
};

pub(crate) const EYE_SLASH: Icon = Icon {
    circle: None,
    lines: &[&[(48., 40.), (208., 216.)]],
    curves: &[
        Step::From((154.91, 157.6)),
        Step::Arc(40., true, (101.09, 98.4)),
        Step::From((135.53, 88.71)),
        Step::Arc(40., true, (167.83, 124.24)),
        Step::From((208.61, 169.1)),
        Step::Curve((230.41, 149.58), (240., 128.), (240., 128.)),
        Step::Curve((240., 128.), (208., 56.), (128., 56.)),
        Step::Arc(126., false, (107.32, 57.68)),
        Step::From((74., 68.6)),
        Step::Curve((33.23, 89.24), (16., 128.), (16., 128.)),
        Step::Curve((16., 128.), (48., 200.), (128., 200.)),
        Step::Arc(118.05, false, (182., 187.4)),
    ],
};

pub(crate) const FOLDER: Icon = Icon {
    circle: None,
    lines: &[],
    curves: &[
        Step::From((32., 80.)),
        Step::Line((32., 56.)),
        Step::Arc(8., true, (40., 48.)),
        Step::Line((92.69, 48.)),
        Step::Arc(8., true, (98.34, 50.34)),
        Step::Line((128., 80.)),
        Step::From((32., 80.)),
        Step::Line((216., 80.)),
        Step::Arc(8., true, (224., 88.)),
        Step::Line((224., 200.89)),
        Step::Arc(7.11, true, (216.89, 208.)),
        Step::Line((39.38, 208.)),
        Step::Arc(7.38, true, (32., 200.62)),
        Step::Line((32., 80.)),
    ],
};

pub(crate) const FOLDER_OPEN: Icon = Icon {
    circle: None,
    lines: &[],
    curves: &[
        Step::From((32., 208.)),
        Step::Line((32., 64.)),
        Step::Arc(8., true, (40., 56.)),
        Step::Line((93.34, 56.)),
        Step::Arc(8., true, (98.14, 57.6)),
        Step::Line((128., 80.)),
        Step::Line((200., 80.)),
        Step::Arc(8., true, (208., 88.)),
        Step::Line((208., 112.)),
        Step::From((32., 208.)),
        Step::Line((62.18, 117.47)),
        Step::Arc(8., true, (69.77, 112.)),
        Step::Line((232., 112.)),
        Step::Arc(8., true, (239.59, 122.53)),
        Step::Line((211.1, 208.)),
        Step::Line((32., 208.)),
    ],
};

pub(crate) const FILE: Icon = Icon {
    circle: None,
    lines: &[&[(152., 32.), (152., 88.), (208., 88.)]],
    curves: &[
        Step::From((200., 224.)),
        Step::Line((56., 224.)),
        Step::Arc(8., true, (48., 216.)),
        Step::Line((48., 40.)),
        Step::Arc(8., true, (56., 32.)),
        Step::Line((152., 32.)),
        Step::Line((208., 88.)),
        Step::Line((208., 216.)),
        Step::Arc(8., true, (200., 224.)),
    ],
};

pub(crate) const CARET_UP_DOWN: Icon = Icon {
    circle: None,
    lines: &[
        &[(80., 176.), (128., 224.), (176., 176.)],
        &[(80., 80.), (128., 32.), (176., 80.)],
    ],
    curves: &[],
};

pub(crate) const ARROW_DOWN: Icon = Icon {
    circle: None,
    lines: &[
        &[(128., 40.), (128., 216.)],
        &[(56., 144.), (128., 216.), (200., 144.)],
    ],
    curves: &[],
};

pub(crate) const ARROW_UP: Icon = Icon {
    circle: None,
    lines: &[
        &[(128., 216.), (128., 40.)],
        &[(56., 112.), (128., 40.), (200., 112.)],
    ],
    curves: &[],
};

pub(crate) const UPLOAD: Icon = Icon {
    circle: None,
    lines: &[
        &[(128., 144.), (128., 32.)],
        &[(88., 72.), (128., 32.), (168., 72.)],
        &[(216., 144.), (216., 208.), (40., 208.), (40., 144.)],
    ],
    curves: &[],
};

pub(crate) const ARROW_CLOCKWISE: Icon = Icon {
    circle: None,
    lines: &[&[(184., 104.), (232., 104.), (232., 56.)]],
    curves: &[
        Step::From((188.4, 192.)),
        Step::Arc(88., true, (40., 128.)),
        Step::Arc(88., true, (190.23, 65.77)),
        Step::Line((232., 104.)),
    ],
};

pub(crate) const PLAY: Icon = Icon {
    circle: None,
    lines: &[],
    curves: &[
        Step::From((72., 39.88)),
        Step::Line((72., 216.12)),
        Step::Arc(8., false, (84.15, 222.81)),
        Step::Line((228.23, 134.69)),
        Step::Arc(7.82, false, (228.23, 121.31)),
        Step::Line((84.15, 33.19)),
        Step::Arc(8., false, (72., 39.88)),
    ],
};

pub(crate) const PAUSE: Icon = Icon {
    circle: None,
    lines: &[
        &[
            (152., 40.),
            (208., 40.),
            (208., 216.),
            (152., 216.),
            (152., 40.),
        ],
        &[
            (48., 40.),
            (104., 40.),
            (104., 216.),
            (48., 216.),
            (48., 40.),
        ],
    ],
    curves: &[],
};

impl Icon {
    pub fn draw(&'static self, side: f32, ink: Hsla) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| self.paint(bounds, 0., ink, window),
        )
        .flex_none()
        .size(px(side))
    }

    /// Draw the glyph in the surrounding text color, turned about its middle.
    pub fn turned(&'static self, side: f32, turns: f32) -> impl IntoElement {
        let paint = move |bounds, (), window: &mut Window, _: &mut App| {
            self.paint(bounds, turns, window.text_style().color, window);
        };
        canvas(|_, _, _| (), paint).flex_none().size(px(side))
    }

    /// Fill the box around the glyph and use its text color.
    pub fn fitted(&'static self) -> impl IntoElement {
        let paint = move |bounds, (), window: &mut Window, _: &mut App| {
            self.paint(bounds, 0., window.text_style().color, window);
        };
        canvas(|_, _, _| (), paint).size_full()
    }

    fn paint(&self, bounds: Bounds<Pixels>, turns: f32, ink: Hsla, window: &mut Window) {
        let unit = bounds.size.width / GRID;
        let middle = GRID / 2.;
        let (sin, cos) = (turns * TAU).sin_cos();
        let at = |(x, y): (f32, f32)| {
            let (x, y) = (x - middle, y - middle);
            let turned = point(x * cos - y * sin, x * sin + y * cos);
            bounds.origin + turned.map(|v| unit * (v + middle))
        };
        let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: (unit * STROKE).as_f32(),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..StrokeOptions::default()
        }));
        if let Some(Circle {
            middle: (x, y),
            radius,
        }) = self.circle
        {
            let (left, right) = (at((x - radius, y)), at((x + radius, y)));
            let radii = point(unit * radius, unit * radius);
            path.move_to(left);
            path.arc_to(radii, px(0.), false, true, right);
            path.arc_to(radii, px(0.), false, true, left);
        }
        for line in self.lines {
            let mut points = line.iter().copied().map(at);
            if let Some(start) = points.next() {
                path.move_to(start);
            }
            for next in points {
                path.line_to(next);
            }
        }
        for step in self.curves {
            match *step {
                Step::From(to) => path.move_to(at(to)),
                Step::Line(to) => path.line_to(at(to)),
                Step::Curve(a, b, to) => path.cubic_bezier_to(at(to), at(a), at(b)),
                Step::Arc(radius, clockwise, to) => {
                    let radii = point(unit * radius, unit * radius);
                    path.arc_to(radii, px(0.), false, clockwise, at(to));
                }
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    }
}
