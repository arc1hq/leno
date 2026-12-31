use crate::{Change, State, fields::field_width, samples};
use leno_rune_ui::{
    Accordion, Collapsible,
    accordion::{Input, Model},
    label,
};
use rune::{El, col};

#[cfg(test)]
mod tests;

pub struct Panels {
    pub(super) recovery: bool,
    pub(super) questions: Model,
}

impl Default for Panels {
    fn default() -> Self {
        let mut questions = Model::single();
        questions.on(&samples::QUESTIONS[0].0.into(), Input::Open);
        Self {
            recovery: true,
            questions,
        }
    }
}

fn answer(s: &State, text: &str) -> El {
    let font = s.theme.metrics.disclosure.content;
    label(text, font, s.theme.muted).wrap().w_full()
}

/// Keep the first row still while a panel below it opens.
fn stage(s: &State, content: El) -> El {
    col().w_full().h(224.).max_w(field_width(s)).child(content)
}

pub fn collapsible(s: &State) -> El {
    let (title, text) = samples::RECOVERY;
    let codes = Collapsible::new(s.theme, title, s.disclosures.recovery)
        .disabled(s.disabled)
        .build("recovery", answer(s, text), |s: &mut State, open, tx| {
            s.queue(Change::Recovery(open), tx);
        });
    stage(s, codes)
}

pub fn accordion(s: &State) -> El {
    let questions = samples::QUESTIONS
        .into_iter()
        .fold(Accordion::new(s.theme), |list, (key, title, text)| {
            list.item_enabled(key, title, answer(s, text), !s.disabled)
        })
        .build(
            "questions",
            &s.disclosures.questions,
            |s: &mut State, key, tx| s.queue(Change::Question(key.into()), tx),
        );
    stage(s, questions)
}
