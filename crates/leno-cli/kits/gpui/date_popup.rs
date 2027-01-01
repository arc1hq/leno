// SPDX-License-Identifier: MIT-0

//! A calendar in a popover, for any control that holds a date.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, App, Div, FocusHandle, Focusable, FontWeight, Pixels, SharedString, Window, div,
    prelude::*, px,
};
use leno_gpui::{
    choices,
    date_field::Format,
    panels::{Popup, Surface},
};

use super::{
    button::{ButtonKind, raised},
    calendar::{self, Calendar, Event, Status, Value},
    controls::ButtonSize,
    date_typed::Typed,
    popup::{GAP, surface},
    style::{Theme, typography},
    theme::{MOTION, SPACE},
};

/// A date or a range that one press picks, such as the last seven days.
#[derive(Clone, Debug)]
pub struct Preset {
    label: SharedString,
    value: Value,
}

impl Preset {
    pub fn new(label: impl Into<SharedString>, value: Value) -> Self {
        Self {
            label: label.into(),
            value,
        }
    }
}

/// The calendar and whether it is open.
#[derive(Clone)]
pub struct Model {
    pub(crate) popup: Popup,
    pub(crate) calendar: calendar::Model,
    pub(crate) typed: Option<Rc<Typed>>,
    opened: Rc<Cell<bool>>,
}

impl Model {
    pub fn new(key: impl Into<SharedString>, cx: &App) -> Self {
        let key = key.into();
        let calendar = calendar::Model::new(cx);
        let popup = Popup::popover(format!("{key}-popup"), cx);
        popup.set_initial_focus(Some(calendar.focus_handle(cx)));
        Self {
            popup,
            calendar,
            typed: None,
            opened: Rc::default(),
        }
    }

    /// Let people type the date as well, in the order of this format. A range gets a
    /// start and an end. Several dates, and a format with a time, keep the button.
    ///
    /// A date that the rules do not allow stays in the field with its reason, and the
    /// value is empty until it is right.
    #[must_use]
    pub fn typed(mut self, format: Format) -> Self {
        self.typed = Typed::new(format, self.calendar.clone());
        self
    }

    /// Show the value again in place of a typed date that is unfinished or not
    /// allowed, such as when a form is reset. Request a new frame after it.
    pub fn reset(&self) {
        if let Some(typed) = &self.typed {
            typed.forget();
        }
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Focus goes back to where it was once the calendar closes.
    pub fn open(&self, window: &mut Window, cx: &mut App) {
        self.popup.open(window, cx);
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        self.popup.close(window, cx);
    }

    /// The calendar inside, to show a month.
    pub fn calendar(&self) -> &calendar::Model {
        &self.calendar
    }
}

impl Focusable for Model {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        let typed = self.typed.as_ref().and_then(|typed| typed.focus_handle(cx));
        typed.unwrap_or_else(|| self.popup.trigger_focus().clone())
    }
}

pub(crate) type OnChange = Rc<dyn Fn(&Value, &mut Window, &mut App)>;

/// What floats below the control: the presets and the calendar.
pub(crate) struct DatePopup {
    pub theme: Theme,
    pub name: SharedString,
    pub calendar: Calendar,
    pub presets: Vec<Preset>,
    pub rtl: bool,
}

impl DatePopup {
    /// Put the calendar beside `anchor`. Something in it opens the popup, such as a
    /// button from [`Popup::trigger`].
    pub fn attach(
        self,
        anchor: impl IntoElement,
        model: &Model,
        value: &Value,
        on_change: OnChange,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let popup = &model.popup;
        let edge = if self.rtl {
            Anchor::BottomRight
        } else {
            Anchor::BottomLeft
        };
        popup.set_placement(edge, px(GAP));
        if model.opened.replace(popup.is_open()) != popup.is_open() && popup.is_open() {
            model.calendar.restart();
            let typed = model.typed.as_ref().and_then(|typed| typed.date(cx));
            if let Some(date) = typed.filter(|_| value.is_empty()) {
                model.calendar.reveal(date);
            }
        }
        let surface =
            |window: &mut Window, cx: &mut App| self.content(model, value, on_change, window, cx);
        popup.attach(anchor, surface, window, cx)
    }

    fn content(
        self,
        model: &Model,
        value: &Value,
        on_change: OnChange,
        window: &mut Window,
        cx: &mut App,
    ) -> Surface {
        let t = self.theme;
        let popup = &model.popup;
        let room = popup.available_size(window);
        let days = px(self.calendar.full_width());
        let above = self.presets_width(window) + days > room.width;
        let presets = (!self.presets.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .gap(px(SPACE.tight))
                .p(px(SPACE.stack))
                .border_color(t.border)
                .map(|el| match (above, self.rtl) {
                    (true, rtl) => el
                        .w(days)
                        .flex_wrap()
                        .border_b_1()
                        .when(rtl, Styled::flex_row_reverse),
                    (false, true) => el.flex_col().border_l_1(),
                    (false, false) => el.flex_col().border_r_1(),
                })
                .children(
                    self.presets
                        .iter()
                        .enumerate()
                        .map(|(at, preset)| self.preset(at, preset, popup, value, &on_change)),
                )
        });
        let close = popup.clone();
        let on = move |event: &Event, window: &mut Window, cx: &mut App| match event {
            Event::Change(value) => on_change(value, window, cx),
            Event::Picked => close.close(window, cx),
            Event::Turned(_) => {}
        };
        let mut calendar = self.calendar;
        // A press on the selected day closes the popup instead of clearing it.
        calendar.rules.required |= !matches!(value, Value::Multiple(_));
        let calendar = calendar.bind(&model.calendar, value, Rc::new(on), window, cx);
        let body = div()
            .id(format!("{}-body", popup.id()))
            .flex()
            .map(|el| match (above, self.rtl) {
                (true, _) => el.flex_col(),
                (false, true) => el.flex_row_reverse(),
                (false, false) => el,
            })
            .min_h_0()
            .overflow_scroll()
            .children(presets)
            .child(calendar);
        let panel = surface(div(), &t)
            .id(popup.id())
            .aria_label(self.name)
            .flex()
            .flex_col()
            .max_w(room.width)
            .max_h(room.height)
            .child(body);
        Surface::new(panel).motion(
            MOTION.overlay.seconds * t.motion_scale(),
            MOTION.exit.seconds * t.motion_scale(),
        )
    }

    /// The room that the presets need beside the calendar.
    fn presets_width(&self, window: &Window) -> Pixels {
        let size = ButtonSize::Sm.metrics(&self.theme);
        let mut style = window.text_style();
        style.font_weight = FontWeight(size.font.weight);
        let widest = self.presets.iter().map(|preset| {
            let run = style.to_run(preset.label.len());
            let text = window.text_system();
            let line = text.shape_line(preset.label.clone(), px(size.font.size), &[run], None);
            line.width()
        });
        widest.fold(px(0.), Pixels::max) + px(2. * (size.padding + SPACE.stack) + 1.)
    }

    fn preset(
        &self,
        at: usize,
        preset: &Preset,
        popup: &Popup,
        value: &Value,
        on_change: &OnChange,
    ) -> impl IntoElement + use<> {
        let t = &self.theme;
        let current = preset.value == *value;
        let status = if self.calendar.allows(&preset.value) {
            Status::Enabled
        } else {
            Status::Unavailable
        };
        let size = ButtonSize::Sm.metrics(t);
        let key = format!("{}-preset-{at}", popup.id());
        let face = div()
            .id(key.clone())
            .debug_selector(move || key)
            .aria_label(preset.label.clone())
            .flex()
            .items_center()
            .max_w_full()
            .h(px(size.height))
            .px(px(size.padding))
            .rounded(px(size.radius))
            .whitespace_nowrap()
            .cursor_default()
            .when(self.rtl, Styled::flex_row_reverse)
            .child(div().min_w_0().truncate().child(preset.label.clone()));
        let face = raised(typography(face, size.font), t, ButtonKind::Ghost, status)
            .when(current, |el| el.bg(t.item_highlight));
        let (next, close, on_change) = (preset.value.clone(), popup.clone(), on_change.clone());
        choices::toggle(face, current, status, move |_, window, cx| {
            if !current {
                on_change(&next, window, cx);
            }
            close.close(window, cx);
        })
    }
}
