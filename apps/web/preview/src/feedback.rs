use crate::{Change, State, samples};
use leno_rune_ui::{
    ButtonKind, Controls, Progress, Toast, Toaster, Toasts, theme::SPACE, toast::Kind,
};
use rune::{El, Tx, col, row};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct Feedback {
    pub(super) toasts: Toasts,
    saving: Option<(String, f64)>,
    step: usize,
}

impl Feedback {
    pub(super) fn advance(&mut self) {
        self.step = (self.step + 1) % samples::UPLOADED.len();
    }

    pub(super) fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let closed = self.toasts.poll(tx);
        let Some((id, _)) = self.saving.take_if(|(_, due)| now >= *due) else {
            return closed;
        };
        let saved = Toast::new("Changes saved")
            .description(samples::SAVED)
            .kind(Kind::Success);
        self.toasts.settle(&id, saved, tx);
        true
    }
}

pub fn progress(s: &State) -> El {
    let bar = Progress::new(
        s.theme,
        "Uploading photos",
        samples::UPLOADED[s.feedback.step],
    )
    .label(true)
    .build();
    let advance = Controls::new(s.theme).disabled(s.disabled).button(
        "advance",
        "Advance",
        ButtonKind::Outline,
        |s: &mut State, tx| s.queue(Change::Step, tx),
    );
    col()
        .w_full()
        .max_w(crate::fields::field_width(s))
        .items_start()
        .gap(SPACE.card)
        .child(bar)
        .child(advance)
}

pub fn toast(s: &State) -> El {
    let controls = Controls::new(s.theme).disabled(s.disabled);
    let archive = controls.button(
        "archive",
        "Archive",
        ButtonKind::Outline,
        |s: &mut State, tx| {
            let archived = Toast::new("Project archived")
                .description(samples::ARCHIVED)
                .kind(Kind::Success)
                .timeout(10.0)
                .action("Undo");
            s.feedback.toasts.add(archived, tx);
        },
    );
    let save = controls
        .disabled(s.disabled || s.feedback.saving.is_some())
        .button("save", "Save", ButtonKind::Outline, |s: &mut State, tx| {
            let id = s.feedback.toasts.loading(Toast::new("Saving changes"), tx);
            let due = tx.clock() + samples::SAVE_SECONDS;
            tx.wake_at(due);
            s.feedback.saving = Some((id, due));
        });
    row().gap(SPACE.stack).child(archive).child(save)
}

/// The one stack that every preview shares.
pub fn toaster(s: &State) -> El {
    Toaster::new(s.theme)
        .on_action(|s: &mut State, id, tx| {
            s.moves.mail.undo(id);
            s.feedback.toasts.close(id, tx);
        })
        .build(&s.feedback.toasts, |s: &mut State| &mut s.feedback.toasts)
}
