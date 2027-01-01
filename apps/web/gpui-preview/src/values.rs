//! Demos of controls that hold one value: a score, a color or a text.
use gpui::{AnyElement, Context, Entity, Hsla, SharedString, Window, div, prelude::*, px};
use leno_gpui_ui::{
    ButtonKind, ColorPicker, Controls, Editable, Progress, Rating, Theme,
    color_picker::{self, Color},
    editable::{self, Save},
    rating::Scale,
    theme::{SPACE, TYPE},
    typography,
};

use super::{Gallery, field_width, samples, wide};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    Title,
    Summary,
}

pub struct Values {
    pub score: Option<f32>,
    pub accent: Entity<color_picker::Model>,
    pub plan: Entity<editable::Model<Part>>,
    pub title: SharedString,
    pub summary: SharedString,
}

impl Values {
    pub fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        let first = Color::packed(samples::ACCENTS[0].1);
        let accent = cx.new(|cx| color_picker::Model::new("accent", first, window, cx));
        cx.observe(&accent, |_, _, cx| cx.notify()).detach();
        let plan = cx.new(|cx| editable::Model::new(window, cx));
        plan.update(cx, |plan, _| {
            plan.set_check(|part, text, _| {
                samples::check_title(*part == Part::Title, text).map_err(Into::into)
            });
        });
        cx.subscribe(&plan, |s, _, save: &Save<Part>, cx| {
            match save.item {
                Part::Title => s.values.title = save.text.clone(),
                Part::Summary => s.values.summary = save.text.clone(),
            }
            cx.notify();
        })
        .detach();
        Self {
            score: Some(3.5),
            accent,
            plan,
            title: samples::PLAN.0.into(),
            summary: samples::PLAN.1.into(),
        }
    }
}

pub fn rating(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let score = s.values.score;
    let yours = Rating::new(t, "score", "Your rating")
        .scale(Scale::new(5).half(true).clearable(true))
        .disabled(s.disabled)
        .build(
            score,
            cx.listener(|s, score: &Option<f32>, _, cx| {
                s.values.score = *score;
                cx.notify();
            }),
            window,
            cx,
        );
    let (average, reviews) = samples::AVERAGE;
    let everyone = Rating::new(t, "average", "Average rating").display(average);
    let block = |title: &'static str, stars, words: &'static str| {
        typography(div(), TYPE.body)
            .flex()
            .flex_col()
            .w(px(144.))
            .gap(px(SPACE.stack))
            .child(typography(div(), TYPE.body_strong).child(title))
            .child(stars)
            .child(div().text_color(t.muted).child(words))
    };
    div()
        .flex()
        .flex_wrap()
        .justify_center()
        .max_w_full()
        .gap(px(SPACE.section))
        .child(block("Your rating", yours, samples::score_words(score)))
        .child(block("Average", everyone, reviews))
        .into_any_element()
}

/// The theme with another accent color.
fn accented(mut theme: Theme, color: Color) -> Theme {
    let fill = |color: Color| -> Hsla {
        let fill: Hsla = gpui::rgb(color.to_packed()).into();
        fill.alpha(color.alpha())
    };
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

pub fn color_picker(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let picker = ColorPicker::new(t, "Accent color")
        .opacity(true)
        .swatches(samples::ACCENTS.map(|(name, rgb)| (name, Color::packed(rgb))))
        .disabled(s.disabled)
        .build(&s.values.accent, window, cx);
    let (name, hours, action) = samples::BAKERY;
    let own = accented(t, s.values.accent.read(cx).color());
    let order = Controls::new(own).button("order", action, ButtonKind::Primary, |_, _, _| {});
    let card = div()
        .flex()
        .flex_col()
        .gap(px(SPACE.group))
        .p(px(SPACE.group))
        .rounded(px(t.radii.lg))
        .border_1()
        .border_color(t.border)
        .bg(t.surface)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE.tight))
                .child(typography(div(), TYPE.body_strong).child(name))
                .child(
                    typography(div(), TYPE.small)
                        .text_color(t.muted)
                        .child(hours),
                ),
        )
        .child(Progress::new(own, "Orders today", Some(65.)).build("orders", window, cx))
        .child(div().flex().child(order));
    let width = wide(392., window);
    let narrow = width < px(360.);
    div()
        .flex()
        .w(width)
        .gap(px(SPACE.card))
        .child(div().flex_1().min_w_0().child(picker))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .w(px(if narrow { 104. } else { 152. }))
                .gap(px(SPACE.group))
                .child(card)
                .child(
                    typography(div(), TYPE.small)
                        .text_color(t.muted)
                        .child(samples::COLOR_HINT),
                ),
        )
        .into_any_element()
}

pub fn editable(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let title = Editable::new(t, "title", "Title")
        .font(TYPE.heading)
        .placeholder("Title")
        .disabled(s.disabled)
        .build(
            &s.values.plan,
            Part::Title,
            s.values.title.clone(),
            window,
            cx,
        );
    let summary = Editable::new(t, "summary", "Summary")
        .placeholder("Add a summary")
        .disabled(s.disabled)
        .build(
            &s.values.plan,
            Part::Summary,
            s.values.summary.clone(),
            window,
            cx,
        );
    div()
        .flex()
        .flex_col()
        .w(field_width(s, window) + px(SPACE.card))
        .max_w_full()
        .gap(px(SPACE.tight))
        .child(title)
        .child(summary)
        .child(
            typography(div(), TYPE.small)
                .px(px(t.control().padding + 1.))
                .pt(px(SPACE.stack))
                .text_color(t.muted)
                .child(samples::PLAN_HINT),
        )
        .into_any_element()
}
