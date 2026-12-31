use crate::{State, fields::field_width, samples};
use leno_rune_ui::{
    NumberInput, OtpInput, PasswordInput,
    number_input::{self, Number},
    otp_input::{self, Event},
    theme::SPACE,
};
use rune::{El, TextEdit, col};

#[cfg(test)]
mod tests;

pub struct Inputs {
    pub(super) password: TextEdit,
    pub(super) shown: bool,
    pub(super) guests: number_input::Model,
    pub(super) budget: number_input::Model,
    pub(super) code: otp_input::Model,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            password: TextEdit::new(samples::PASSWORD).secure(),
            shown: false,
            guests: number_input::Model::new(Some(samples::GUESTS.0), GUESTS),
            budget: number_input::Model::new(Some(samples::BUDGET.0), BUDGET),
            code: otp_input::Model::default(),
        }
    }
}

const GUESTS: Number = Number::new().range(samples::GUESTS.1, samples::GUESTS.2);
const BUDGET: Number = Number::new()
    .range(0.0, f64::INFINITY)
    .step(samples::BUDGET.1)
    .decimals(2)
    .grouped();

pub fn password_input(s: &State) -> El {
    PasswordInput::new("password", "Password")
        .description("Use at least 12 characters.")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.inputs.password,
            s.inputs.shown,
            |s: &mut State| &mut s.inputs.password,
            |_, _, _| {},
            |s, shown, _| s.inputs.shown = shown,
        )
        .max_w(field_width(s))
}

pub fn number_input(s: &State) -> El {
    let guests = NumberInput::new("guests", "Guests")
        .number(GUESTS)
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.inputs.guests,
            |s: &mut State| &mut s.inputs.guests,
            |_, _, _| {},
        );
    let budget = NumberInput::new("budget", "Budget")
        .number(BUDGET)
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.inputs.budget,
            |s: &mut State| &mut s.inputs.budget,
            |_, _, _| {},
        );
    col()
        .w_full()
        .max_w(field_width(s))
        .gap(SPACE.card)
        .child(guests)
        .child(budget)
}

pub fn otp_input(s: &State) -> El {
    let complete = s.inputs.code.value().len() == samples::CODE_LENGTH;
    let input = OtpInput::new("code", "Verification code")
        .length(samples::CODE_LENGTH)
        .split(3)
        .description(if complete {
            "Code complete"
        } else {
            "Enter the code from your email."
        })
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.inputs.code,
            |s: &mut State| &mut s.inputs.code,
            |_: &mut State, event, tx| {
                if matches!(event, Event::Complete(_)) {
                    tx.animated();
                }
            },
        );
    col().max_w_full().px(SPACE.stack).child(input)
}
