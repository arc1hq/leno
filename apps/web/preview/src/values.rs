//! Demos of controls that hold one value: a score, a color or a text.
use crate::{State, fields::field_width, samples};
use leno_rune_ui::{
    ButtonKind, ColorPicker, Controls, Editable, Progress, Rating, Theme,
    color_picker::{self, Color},
    editable, label,
    rating::{self, Scale},
    theme::{SPACE, TYPE},
};
use rune::{El, col, row};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    Title,
    Summary,
}

pub struct Values {
    stars: rating::Model,
    score: Option<f32>,
    accent: color_picker::Model,
    plan: editable::Model<Part>,
    title: String,
    summary: String,
}

impl Default for Values {
    fn default() -> Self {
        let accent = Color::packed(samples::ACCENTS[0].1);
        Self {
            stars: rating::Model::new("score", Scale::new(5).half(true).clearable(true)),
            score: Some(3.5),
            accent: color_picker::Model::new("accent", accent),
            plan: editable::Model::new("plan-field"),
            title: samples::PLAN.0.into(),
            summary: samples::PLAN.1.into(),
        }
    }
}

pub fn rating(s: &State) -> El {
    let t = s.theme;
    let score = s.values.score;
    let mut stars = s.values.stars.clone();
    stars.disabled = s.disabled;
    let yours = Rating::new(t, "Your rating").build(&stars, score, |s: &mut State, input, tx| {
        s.values.stars.disabled = s.disabled;
        if let Some(change) = s.values.stars.on(input, s.values.score, tx) {
            s.values.score = change.score;
        }
    });
    let (average, reviews) = samples::AVERAGE;
    let everyone = Rating::new(t, "Average rating").display("average", average, 5);
    let block = |title: &'static str, stars: El, words: &'static str| {
        col()
            .w(144.0)
            .gap(SPACE.stack)
            .child(label(title, TYPE.body_strong, t.ink))
            .child(stars)
            .child(label(words, TYPE.body, t.muted))
    };
    row()
        .flex_wrap()
        .justify_center()
        .max_w_full()
        .gap(SPACE.section)
        .child(block("Your rating", yours, samples::score_words(score)))
        .child(block("Average", everyone, reviews))
}

/// The theme with another accent color.
fn accented(mut theme: Theme, color: Color) -> Theme {
    let fill = |color: Color| rune::Color::srgb(color.to_packed()).alpha(color.alpha());
    let text = if color.alpha() < 0.5 {
        theme.ink
    } else if color.contrast(Color::WHITE) > color.contrast(Color::BLACK) {
        fill(Color::WHITE)
    } else {
        fill(Color::BLACK)
    };
    let hover = color.with_alpha(color.alpha() * 0.9);
    theme.colors = theme.colors.with_accent(fill(color), fill(hover), text);
    theme
}

pub fn color_picker(s: &State) -> El {
    let t = s.theme;
    let picker = ColorPicker::new(t, "Accent color")
        .opacity(true)
        .swatches(&samples::ACCENTS.map(|(name, rgb)| (name, Color::packed(rgb))))
        .disabled(s.disabled)
        .build(
            &s.values.accent,
            |s: &mut State| &mut s.values.accent,
            |s, event, tx| {
                s.values.accent.on(event, tx);
            },
        );
    let (name, hours, action) = samples::BAKERY;
    let own = accented(t, s.values.accent.color());
    let order =
        Controls::new(own).button("order", action, ButtonKind::Primary, |_: &mut State, _| {});
    let card = col()
        .gap(SPACE.group)
        .padding(SPACE.group)
        .radius(t.radii.lg)
        .border(t.metrics.separator, t.border)
        .fill(t.surface)
        .child(
            col()
                .gap(SPACE.tight)
                .child(label(name, TYPE.body_strong, t.ink).wrap())
                .child(label(hours, TYPE.small, t.muted).wrap()),
        )
        .child(Progress::new(own, "Orders today", Some(65.0)).build())
        .child(row().child(order));
    let width = (s.stage.get().0 - SPACE.card).min(392.0);
    row()
        .w(width)
        .gap(SPACE.card)
        .child(col().grow(1.0).min_w(0.0).shrink().child(picker))
        .child(
            col()
                .w(if width < 360.0 { 104.0 } else { 152.0 })
                .gap(SPACE.group)
                .child(card)
                .child(label(samples::COLOR_HINT, TYPE.small, t.muted).wrap()),
        )
}

pub fn editable(s: &State) -> El {
    let t = s.theme;
    let text = |part, key, name| {
        let (value, font, hint) = match part {
            Part::Title => (&s.values.title, TYPE.heading, "Title"),
            Part::Summary => (&s.values.summary, TYPE.input, "Add a summary"),
        };
        Editable::new(t, key, name)
            .font(font)
            .placeholder(hint)
            .disabled(s.disabled)
            .build(
                &s.values.plan,
                part,
                value,
                |s: &mut State| &mut s.values.plan,
                |s, event, tx| {
                    let check = |part: &Part, text: &str| {
                        samples::check_title(*part == Part::Title, text).map_err(Into::into)
                    };
                    if let Some(save) = s.values.plan.on(event, check, tx) {
                        match save.item {
                            Part::Title => s.values.title = save.text,
                            Part::Summary => s.values.summary = save.text,
                        }
                    }
                },
            )
    };
    col()
        .w(field_width(s) + SPACE.card)
        .gap(SPACE.tight)
        .child(text(Part::Title, "title", "Title"))
        .child(text(Part::Summary, "summary", "Summary"))
        .child(
            label(samples::PLAN_HINT, TYPE.small, t.muted)
                .px(t.control().padding)
                .pt(SPACE.stack)
                .wrap(),
        )
}
