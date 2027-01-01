//! Demos of controls that say where someone is: a page, a step or a moment.
use crate::{
    State,
    fields::field_width,
    samples::{self, Drawing},
};
use leno_rune_ui::{
    ButtonKind, ButtonSize, Controls, Pagination, Stepper, Timeline, label,
    pagination::Count,
    stepper::{Mark, Step},
    theme::{SPACE, TYPE},
    timeline::Event,
};
use rune::{Color, El, LiveRegion, Shape, canvas, col, row};

#[cfg(test)]
mod tests;

pub struct Journey {
    page: usize,
    setup: samples::Setup,
    delivered: bool,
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

pub fn pagination(s: &State) -> El {
    let t = s.theme;
    let narrow = s.stage.get().0 < 440.0;
    let invoices = samples::invoices(s.journey.page).map(|(number, customer, total)| {
        row()
            .gap(SPACE.card)
            .child(label(number, TYPE.input, t.muted).w(56.0))
            .child(label(customer, TYPE.input, t.ink).grow(1.0))
            .child(label(total, TYPE.input, t.ink))
    });
    let pages = Pagination::new(t, "pages", "Invoices")
        .short(narrow)
        .disabled(s.disabled)
        .build(
            s.journey.page,
            Count::Known(samples::PAGES),
            |s: &mut State, page, _| s.journey.page = page,
        );
    col()
        .items_center()
        .gap(SPACE.section)
        .child(
            col()
                .w(if narrow { 240.0 } else { 392.0 })
                .gap(SPACE.group)
                .children(invoices),
        )
        .child(pages.self_center())
}

pub fn stepper(s: &State) -> El {
    let t = s.theme;
    let setup = s.journey.setup;
    let vertical = s.options.vertical || s.stage.get().0 < 408.0;
    let steps = samples::SETUP.map(|(key, title, _)| {
        let step = Step::new(key, title).disabled(s.disabled);
        match key {
            "link" if setup.taken => step.mark(Mark::Failed),
            "team" => step.description("Optional"),
            _ => step,
        }
    });
    let steps = Stepper::new(t, "setup", "New workspace", &steps);
    let steps = if vertical { steps.vertical() } else { steps };
    let steps = steps.build(setup.key(), |s: &mut State, step, _| {
        s.journey.setup.go(step);
    });
    let ui = Controls::new(t);
    let back = ui.disabled(s.disabled || setup.is_first()).button(
        "back",
        "Back",
        ButtonKind::Outline,
        |s: &mut State, _| s.journey.setup.back(),
    );
    let next = ui.disabled(s.disabled).button(
        "next",
        setup.next_label(),
        ButtonKind::Primary,
        |s: &mut State, _| s.journey.setup.next(),
    );
    // In line with the numbers of the steps.
    let inset = t.metrics.stepper.inset;
    col()
        .w(if vertical { field_width(s) } else { 408.0 })
        .gap(SPACE.group)
        .child(steps)
        .child(
            label(setup.text(), TYPE.body, t.muted)
                .px(inset)
                .wrap()
                .live_region(LiveRegion::Polite),
        )
        .child(row().px(inset).gap(SPACE.stack).child(back).child(next))
}

fn drawing(lines: Drawing, side: f32, ink: Color) -> El {
    let scale = side / 16.0;
    let shape = lines.iter().fold(Shape::new(), |shape, line| {
        let points: Vec<_> = line.iter().map(|at| at.map(|x| x * scale)).collect();
        shape.stroke(points, 1.0, ink)
    });
    canvas(shape).size(side, side).a11y_hidden()
}

pub fn timeline(s: &State) -> El {
    let t = s.theme;
    let mark = |lines| drawing(lines, t.metrics.timeline.icon, t.muted);
    let past = samples::PARCEL.map(|(key, title, time, day, lines)| {
        let event = Event::new(key, title).time(time).heading(day);
        let event = event.icon(mark(lines));
        match samples::PARCEL_NOTE {
            (at, note) if at == key => event.content(label(note, TYPE.body, t.muted)),
            _ => event,
        }
    });
    let delivered = s.journey.delivered;
    let (title, time, action) = if delivered {
        ("Delivered", "14:20", "Undo")
    } else {
        ("Delivery", "Expected by 18:00", "Confirm delivery")
    };
    let confirm = Controls::new(t)
        .button_size(ButtonSize::Xs)
        .disabled(s.disabled)
        .button(
            "confirm",
            action,
            ButtonKind::Outline,
            |s: &mut State, _| {
                s.journey.delivered = !s.journey.delivered;
            },
        );
    let last = Event::new("delivery", title)
        .time(time)
        .icon(mark(samples::HOUSE))
        .content(row().child(confirm));
    let parcel = Timeline::new(t, "parcel", "Parcel", past.into_iter().chain([last]))
        .pending(!delivered)
        .build();
    col().w(field_width(s)).child(parcel)
}
