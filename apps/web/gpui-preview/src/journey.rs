//! Demos of controls that say where someone is: a page, a step or a moment.
use gpui::{
    AnyElement, App, Bounds, Context, Hsla, PathBuilder, Pixels, Role, SharedString, Window,
    canvas, div, point, prelude::*, px,
};
use leno_gpui_ui::{
    ButtonKind, ButtonSize, Pagination, Stepper, Timeline,
    pagination::Count,
    stepper::{Mark, Step},
    theme::{SPACE, TYPE},
    timeline::Event,
    typography,
};

use super::{
    Gallery, field_width,
    samples::{self, Drawing},
};

pub struct Journey {
    pub page: usize,
    pub setup: samples::Setup,
    pub delivered: bool,
}

impl Default for Journey {
    fn default() -> Self {
        Self {
            page: samples::PAGE,
            setup: samples::Setup::default(),
            delivered: false,
        }
    }
}

pub fn pagination(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let narrow = window.viewport_size().width < px(440.);
    let invoices = samples::invoices(s.journey.page).map(|(number, customer, total)| {
        typography(div(), TYPE.input)
            .flex()
            .gap(px(SPACE.card))
            .child(div().w(px(56.)).text_color(t.muted).child(number))
            .child(div().flex_1().child(customer))
            .child(total)
    });
    let pages = Pagination::new(t, "pages", "Invoices")
        .short(narrow)
        .disabled(s.disabled)
        .build(
            s.journey.page,
            Count::Known(samples::PAGES),
            cx.listener(|s, page: &usize, _, cx| {
                s.journey.page = *page;
                cx.notify();
            }),
            window,
            cx,
        );
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(SPACE.section))
        .child(
            div()
                .flex()
                .flex_col()
                .w(px(if narrow { 240. } else { 392. }))
                .gap(px(SPACE.group))
                .children(invoices),
        )
        .child(pages.self_center())
        .into_any_element()
}

pub fn stepper(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let setup = s.journey.setup;
    let vertical = s.options.vertical || window.viewport_size().width < px(408.);
    let steps = samples::SETUP.map(|(key, title, _)| {
        let step = Step::new(key, title).disabled(s.disabled);
        match key {
            "link" if setup.taken => step.mark(Mark::Failed),
            "team" => step.description("Optional"),
            _ => step,
        }
    });
    let steps = Stepper::new(s.theme, "setup", "New workspace", steps);
    let steps = if vertical { steps.vertical() } else { steps };
    let steps = steps.build(
        setup.key(),
        cx.listener(|s, step: &SharedString, _, cx| {
            s.journey.setup.go(step);
            cx.notify();
        }),
        window,
        cx,
    );
    let ui = s.controls();
    let back = ui.disabled(s.disabled || setup.is_first()).button(
        "back",
        "Back",
        ButtonKind::Outline,
        cx.listener(|s, _, _, cx| {
            s.journey.setup.back();
            cx.notify();
        }),
    );
    let next = ui.button(
        "next",
        setup.next_label(),
        ButtonKind::Primary,
        cx.listener(|s, _, _, cx| {
            s.journey.setup.next();
            cx.notify();
        }),
    );
    let width = if vertical {
        field_width(s, window)
    } else {
        px(408.)
    };
    // In line with the numbers of the steps.
    let inset = px(s.theme.metrics.stepper.inset);
    div()
        .flex()
        .flex_col()
        .w(width)
        .gap(px(SPACE.group))
        .child(steps)
        .child(
            typography(div(), TYPE.body)
                .id("about")
                .role(Role::Status)
                .aria_label(setup.text())
                .px(inset)
                .text_color(s.theme.muted)
                .child(setup.text()),
        )
        .child(
            div()
                .flex()
                .px(inset)
                .gap(px(SPACE.stack))
                .child(back)
                .child(next),
        )
        .into_any_element()
}

fn drawing(lines: Drawing, ink: Hsla) -> impl IntoElement {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let scale = bounds.size.width / 16.;
        for line in lines {
            let mut path = PathBuilder::stroke(px(1.));
            for (at, &[x, y]) in line.iter().enumerate() {
                let spot = bounds.origin + point(scale * x, scale * y);
                if at == 0 {
                    path.move_to(spot);
                } else {
                    path.line_to(spot);
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        }
    };
    canvas(|_, _, _| (), paint).size_full()
}

pub fn timeline(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let past = samples::PARCEL.map(|(key, title, time, day, lines)| {
        let event = Event::new(key, title).time(time).heading(day);
        let event = event.icon(drawing(lines, t.muted));
        match samples::PARCEL_NOTE {
            (at, note) if at == key => event.content(note),
            _ => event,
        }
    });
    let delivered = s.journey.delivered;
    let (title, time, action) = if delivered {
        ("Delivered", "14:20", "Undo")
    } else {
        ("Delivery", "Expected by 18:00", "Confirm delivery")
    };
    let confirm = s.controls().button_size(ButtonSize::Xs).button(
        "confirm",
        action,
        ButtonKind::Outline,
        cx.listener(|s, _, _, cx| {
            s.journey.delivered = !s.journey.delivered;
            cx.notify();
        }),
    );
    let last = Event::new("delivery", title)
        .time(time)
        .icon(drawing(samples::HOUSE, t.muted))
        .content(div().flex().child(confirm));
    let parcel = Timeline::new(t, "parcel", "Parcel", past.into_iter().chain([last]))
        .pending(!delivered)
        .build(window, cx);
    div()
        .w(field_width(s, window))
        .child(parcel)
        .into_any_element()
}
