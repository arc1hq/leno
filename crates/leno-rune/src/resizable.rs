//! Panes that people resize by the dividers between them.

use std::cell::RefCell;
use std::rc::Rc;

pub use leno::pattern::panes::{Key as Step, Pane, Panes, Value};
use rune::{Cursor, Direction, El, Key, KeyEvent, Orientation, Phase, Tx};

use crate::gesture::cover;

/// What a divider or the area around it reports. Pass it to [`Model::on`].
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    panes: Rc<[Pane]>,
    divider: usize,
    input: Input,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    Layout(f32),
    Press,
    Drag(f32),
    Release,
    Cancel,
    Key(Step),
    Set(f32),
}

/// The sizes of one row or column of panes.
#[derive(Clone, Debug, Default)]
pub struct Model {
    limits: Rc<[Pane]>,
    /// The limits of the last view, which can change between events.
    drawn: RefCell<Rc<[Pane]>>,
    panes: Option<Panes>,
    saved: Option<Vec<f32>>,
    total: f32,
    /// The size of each pane, until the area reports its own. A new model on an area that
    /// keeps its size would otherwise never hear of it.
    found: Rc<RefCell<Vec<Option<f32>>>>,
}

impl Model {
    /// Start from shares that an earlier [`shares`](Self::shares) returned.
    pub fn restored(shares: Vec<f32>) -> Self {
        Self {
            saved: Some(shares),
            ..Self::default()
        }
    }

    /// Each pane's share of the total, for saving a layout. Empty before the first layout
    /// unless restored.
    pub fn shares(&self) -> &[f32] {
        let saved = self.saved.as_deref().unwrap_or_default();
        self.panes.as_ref().map_or(saved, Panes::shares)
    }

    pub fn collapsed(&self, pane: usize) -> bool {
        self.panes.is_some() && self.panes(&self.current()).collapsed(pane)
    }

    /// The length that the panes share, or zero before the first layout.
    fn total(&self) -> f32 {
        if self.total > 0.0 {
            return self.total;
        }
        let found = self.found.borrow();
        found
            .iter()
            .copied()
            .sum::<Option<f32>>()
            .unwrap_or_default()
    }

    fn current(&self) -> Rc<[Pane]> {
        let drawn = self.drawn.borrow();
        if drawn.is_empty() {
            self.limits.clone()
        } else {
            drawn.clone()
        }
    }

    /// Collapse a collapsible pane, or bring it back to its last size.
    pub fn toggle(&mut self, pane: usize, tx: &mut Tx) -> bool {
        tx.instant();
        if self.panes.is_none() {
            return false;
        }
        let limits = self.current();
        let mut panes = self.panes(&limits);
        let changed = panes.toggle(pane, self.total());
        self.panes = Some(panes);
        self.limits = limits;
        changed
    }

    pub fn dragging(&self) -> Option<usize> {
        self.panes.as_ref().and_then(Panes::dragging)
    }

    /// The panes as they stand under `limits`, before or after the first layout.
    pub fn panes(&self, limits: &[Pane]) -> Panes {
        if let Some(panes) = &self.panes
            && panes.len() == limits.len()
        {
            let mut panes = panes.clone();
            panes.limit(limits);
            return panes;
        }
        let mut next = Panes::new(limits.iter().copied());
        if let Some(shares) = self.saved.as_deref() {
            next.set_shares(shares);
        }
        next
    }

    /// The size of each pane. Before the first layout these are shares of one.
    pub fn sizes(&self, limits: &[Pane]) -> Vec<f32> {
        let panes = self.panes(limits);
        if self.total() > 0.0 {
            panes.sizes(self.total())
        } else {
            panes.shares().to_vec()
        }
    }

    pub fn value(&self, limits: &[Pane], divider: usize) -> Option<Value> {
        self.panes(limits).value(divider, self.total())
    }

    /// Returns `true` once per finished change, when a layout is worth saving.
    pub fn on(&mut self, event: Event, tx: &mut Tx) -> bool {
        let Event {
            panes: limits,
            divider: at,
            input,
        } = event;
        let changed = self.panes.is_none() || *self.limits != *limits;
        let mut panes = self.panes(&limits);
        tx.instant();
        self.limits = limits;
        let total = self.total();
        self.total = total;
        let done = match input {
            Input::Layout(size) => {
                if !changed && (size - total).abs() < 0.01 {
                    tx.live_only();
                }
                self.total = size;
                false
            }
            Input::Press => {
                panes.begin(at, total);
                false
            }
            Input::Drag(by) => {
                if !panes.drag(by) {
                    tx.live_only();
                }
                false
            }
            Input::Release => {
                let held = panes.clone();
                panes.cancel();
                let moved = panes.shares() != held.shares();
                panes = held;
                panes.finish();
                moved
            }
            Input::Cancel => {
                panes.cancel();
                false
            }
            Input::Key(step) => panes.key(at, step, total),
            Input::Set(size) => {
                let from = panes.sizes(total).get(at).copied().unwrap_or_default();
                panes.begin(at, total) && {
                    let moved = panes.drag(size - from);
                    panes.finish();
                    moved
                }
            }
        };
        self.panes = Some(panes);
        done
    }
}

/// The names, limits and direction shared by an area and its dividers.
#[derive(Clone, Debug)]
pub struct Area {
    key: Rc<str>,
    panes: Rc<[Pane]>,
    vertical: bool,
    line: f32,
}

impl Area {
    /// `line` is the thickness of a divider.
    pub fn new(
        key: &str,
        panes: impl IntoIterator<Item = Pane>,
        vertical: bool,
        line: f32,
    ) -> Self {
        Self {
            key: key.into(),
            panes: panes.into_iter().collect(),
            vertical,
            line,
        }
    }

    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    pub fn pane_key(&self, pane: usize) -> String {
        format!("{}-pane-{pane}", self.key)
    }

    pub fn divider_key(&self, divider: usize) -> String {
        format!("{}-divider-{divider}", self.key)
    }

    fn event(&self, divider: usize, input: Input) -> Event {
        Event {
            panes: self.panes.clone(),
            divider,
            input,
        }
    }

    /// Bind the row or column that holds the panes and dividers.
    pub fn area<S: 'static>(
        &self,
        element: El,
        send: impl Fn(&mut S, Event, &mut Tx) + 'static,
    ) -> El {
        let area = self.clone();
        let lines = self.line * self.panes.iter().skip(1).map(|_| 1.0).sum::<f32>();
        element.on_layout_tx(move |s: &mut S, [_, _, w, h], tx| {
            let total = if area.vertical { h } else { w } - lines;
            send(s, area.event(0, Input::Layout(total.max(0.0))), tx);
        })
    }

    /// Size and name one pane. A collapsed pane keeps its content out of reach.
    pub fn pane(&self, element: El, name: &str, pane: usize, model: &Model) -> El {
        model.drawn.replace(self.panes.clone());
        let size = model
            .sizes(&self.panes)
            .get(pane)
            .copied()
            .unwrap_or_default();
        let element = element
            .key(self.pane_key(pane))
            .role("group")
            .label(name)
            .clip_rounded(0.0);
        let element = if self.vertical {
            element.h(0.0).min_h(0.0)
        } else {
            element.w(0.0).min_w(0.0)
        }
        .grow(size)
        .children(self.sizer(pane, model));
        if model.panes(&self.panes).collapsed(pane) {
            element.inert().a11y_hidden()
        } else {
            element
        }
    }

    fn sizer(&self, pane: usize, model: &Model) -> Option<El> {
        if model.total() > 0.0 {
            return None;
        }
        let (found, vertical) = (model.found.clone(), self.vertical);
        found.borrow_mut().resize(self.panes.len(), None);
        let cover = cover(&self.pane_key(pane)).on_layout_any(move |[_, _, w, h], _| {
            if let Some(size) = found.borrow_mut().get_mut(pane) {
                *size = Some(if vertical { h } else { w });
            }
        });
        Some(cover)
    }

    /// Rune leaves separators out of the page in a browser, so there a divider is a slider.
    fn describe(&self, element: El) -> El {
        let slider = cfg!(target_arch = "wasm32");
        let element = if slider {
            element.role("slider").role_description("divider")
        } else {
            element.role("separator")
        };
        // A slider points the way it moves, and a separator the way its line runs.
        element.orientation(if self.vertical == slider {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        })
    }

    /// Bind the divider after pane `divider`, named after that pane.
    pub fn divider<S: 'static>(
        &self,
        element: El,
        name: &str,
        divider: usize,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let (area, notify) = (self.clone(), send.clone());
        let mut element = self
            .handle(
                self.describe(element.key(self.divider_key(divider))),
                divider,
                send.clone(),
            )
            .label(name)
            .controls(self.pane_key(divider))
            .focusable(true)
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                let rtl = tx.key_direction() == Direction::Rtl;
                let Some(step) = step(event, area.vertical, rtl) else {
                    // Rune would take the arrows across the divider as steps too.
                    let across = if area.vertical {
                        [Key::Left, Key::Right]
                    } else {
                        [Key::Up, Key::Down]
                    };
                    return across.contains(&event.key);
                };
                if step != Step::Toggle || !tx.key_repeat() {
                    notify(s, area.event(divider, Input::Key(step)), tx);
                }
                true
            });
        if let Some(Value { now, min, max }) = model.value(&self.panes, divider) {
            element = element
                .range_value(
                    now.round().into(),
                    min.min(now).round().into(),
                    max.max(now).round().into(),
                )
                .range_step(leno::pattern::panes::STEP.into());
        }
        let (area, adjust) = (self.clone(), send.clone());
        let element = element.on_step(move |s: &mut S, by, tx| {
            let large = by.abs() > 1;
            let step = if by > 0 {
                Step::Forward { large }
            } else {
                Step::Back { large }
            };
            adjust(s, area.event(divider, Input::Key(step)), tx);
        });
        let area = self.clone();
        element.on_set_value(move |s: &mut S, size, tx| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a pane is far smaller than f32 can count"
            )]
            let size = size as f32;
            send(s, area.event(divider, Input::Set(size)), tx);
        })
    }

    /// Let the pointer drag a divider by `element`, such as a strip that overlaps the next pane.
    pub fn handle<S: 'static>(
        &self,
        element: El,
        divider: usize,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let area = self.clone();
        element
            .cursor(if self.vertical {
                Cursor::ResizeRow
            } else {
                Cursor::ResizeColumn
            })
            .touch_drag_axis(!self.vertical)
            .hover_group_shared(self.divider_key(divider))
            .on_drag(move |s: &mut S, drag, tx| {
                let input = match drag.phase {
                    Phase::Down if drag.clicks == 2 => Input::Key(Step::Toggle),
                    Phase::Down => Input::Press,
                    Phase::Move if area.vertical => Input::Drag(drag.dy),
                    Phase::Move if drag.direction() == Direction::Rtl => Input::Drag(-drag.dx),
                    Phase::Move => Input::Drag(drag.dx),
                    Phase::Up if drag.cancelled() => Input::Cancel,
                    Phase::Up => Input::Release,
                };
                if drag.phase == Phase::Down {
                    tx.focus(area.divider_key(divider), false);
                }
                send(s, area.event(divider, input), tx);
            })
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated Rune keys to the host"
)]
fn step(event: &KeyEvent, vertical: bool, rtl: bool) -> Option<Step> {
    let mods = event.mods;
    if mods.cmd || mods.ctrl || mods.logo || mods.alt {
        return None;
    }
    let large = mods.shift;
    Some(match event.key {
        Key::Up if vertical => Step::Back { large },
        Key::Down if vertical => Step::Forward { large },
        Key::Left if !vertical && !rtl => Step::Back { large },
        Key::Right if !vertical && !rtl => Step::Forward { large },
        Key::Left if !vertical => Step::Forward { large },
        Key::Right if !vertical => Step::Back { large },
        Key::Home if !large => Step::Min,
        Key::End if !large => Step::Max,
        Key::Enter if !large => Step::Toggle,
        _ => return None,
    })
}
