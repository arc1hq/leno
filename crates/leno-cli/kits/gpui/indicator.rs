// SPDX-License-Identifier: MIT-0

//! The line or pill that moves to the selected tab.

use std::{cell::Cell, f32::consts::TAU, rc::Rc};

use gpui::{
    App, Bounds, BoxShadow, Div, Hsla, Pixels, SharedString, Window, canvas, fill, prelude::*, px,
};
use leno_gpui::tabs::Orientation;
use web_time::Instant;

use super::{
    style::{Theme, ring},
    tabs::{Layout, TabVariant},
    theme::{INDICATOR_DURATION, MOTION, SPACE, inner_radius},
};

pub(crate) fn attach(
    list: Div,
    at: usize,
    key: &SharedString,
    theme: &Theme,
    layout: Layout,
) -> Div {
    let target = Rc::new(Cell::new(None));
    let indicator = Indicator {
        target: target.clone(),
        key: key.clone(),
        duration: theme.indicator_duration(),
        orientation: layout.orientation,
        paint: match layout.variant {
            TabVariant::Line => Paint::Line {
                ink: theme.accent,
                rtl: layout.rtl,
            },
            TabVariant::Pill => Paint::Pill {
                surface: theme.key_surface,
                radius: px(inner_radius(theme.control().radius, SPACE.tight)),
                shadows: [
                    BoxShadow::new(px(0.), px(1.), theme.tab_drop).blur_radius(px(2.)),
                    ring(theme.tab_edge, 0.5),
                    BoxShadow::new(px(0.), px(1.), theme.popup_highlight).inset(),
                ],
            },
        },
    };
    list.child(indicator)
        .on_children_prepainted(move |children, _, _| {
            target.set(children.get(at + 1).copied());
        })
}

enum Paint {
    Line {
        ink: Hsla,
        rtl: bool,
    },
    Pill {
        surface: Hsla,
        radius: Pixels,
        shadows: [BoxShadow; 3],
    },
}

#[derive(IntoElement)]
struct Indicator {
    target: Rc<Cell<Option<Bounds<Pixels>>>>,
    key: SharedString,
    duration: f32,
    orientation: Orientation,
    paint: Paint,
}

impl RenderOnce for Indicator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let vertical = self.orientation == Orientation::Vertical;
        let last = window.use_keyed_state(("tab-indicator", usize::from(vertical)), cx, |_, _| {
            Cell::new(None::<Motion>)
        });
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let Some(target) = self.target.get() else {
                    return;
                };
                let end = if vertical {
                    Span {
                        offset: target.top() - bounds.top(),
                        length: target.size.height,
                    }
                } else {
                    Span {
                        offset: target.left() - bounds.left(),
                        length: target.size.width,
                    }
                };
                let now = cx.background_executor().now();
                let state = last.read(cx);
                let mut motion = state
                    .take()
                    .unwrap_or_else(|| Motion::new(self.key.clone(), end, now));
                let duration = if cx.reduce_motion() {
                    0.
                } else {
                    self.duration
                };
                let (span, running) = motion.sample(self.key, end, now, duration);
                state.set(Some(motion));
                if running {
                    window.request_animation_frame();
                }
                let mut face = target;
                if vertical {
                    face.origin.y = bounds.top() + span.offset;
                    face.size.height = span.length;
                } else {
                    face.origin.x = bounds.left() + span.offset;
                    face.size.width = span.length;
                }
                match self.paint {
                    Paint::Line { ink, rtl } => {
                        let thickness = px(2.);
                        if vertical {
                            if !rtl {
                                face.origin.x = face.right() - thickness;
                            }
                            face.size.width = thickness;
                        } else {
                            face.origin.y = face.bottom() - thickness;
                            face.size.height = thickness;
                        }
                        window.paint_quad(fill(face, ink));
                    }
                    Paint::Pill {
                        surface,
                        radius,
                        shadows,
                    } => {
                        window.paint_drop_shadows(face, radius.into(), &shadows);
                        window.paint_quad(fill(face, surface).corner_radii(radius));
                        window.paint_inset_shadows(face, radius.into(), &shadows);
                    }
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    offset: Pixels,
    length: Pixels,
}

struct Motion {
    key: SharedString,
    start: Span,
    end: Span,
    since: Instant,
}

impl Motion {
    fn new(key: SharedString, end: Span, since: Instant) -> Self {
        Self {
            key,
            start: end,
            end,
            since,
        }
    }

    fn sample(
        &mut self,
        key: SharedString,
        end: Span,
        now: Instant,
        duration: f32,
    ) -> (Span, bool) {
        if key != self.key {
            self.key = key;
            self.start = self.position(now, duration).0;
            self.end = end;
            self.since = now;
        } else if self.end != end {
            self.start = end;
            self.end = end;
        }
        let (span, moving) = self.position(now, duration);
        if !moving {
            self.start = end;
        }
        (span, moving)
    }

    fn position(&self, now: Instant, duration: f32) -> (Span, bool) {
        let elapsed = now.saturating_duration_since(self.since).as_secs_f32();
        if self.start == self.end || elapsed >= duration {
            return (self.end, false);
        }
        let progress = |seconds| {
            let x: f32 = seconds * TAU / MOTION.indicator.seconds;
            1. - (1. + x) * (-x).exp()
        };
        let p = progress(elapsed / duration * INDICATOR_DURATION) / progress(INDICATOR_DURATION);
        let lerp = |a: Pixels, b: Pixels| a + (b - a) * p;
        (
            Span {
                offset: lerp(self.start.offset, self.end.offset),
                length: lerp(self.start.length, self.end.length),
            },
            true,
        )
    }
}
