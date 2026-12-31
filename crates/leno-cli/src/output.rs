//! One report, as text for people or as one JSON document.

use std::fmt::Write as _;

use serde::Serialize;

use crate::failure::{Failure, Question};
use crate::plan::Action;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Done,
    #[default]
    Nothing,
    /// Done, and something is left for the user.
    Attention,
    NeedsAnswer,
    Failed,
}

#[derive(Debug, Serialize)]
struct Error {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    hint: String,
}

/// `schema/output-1.json`. Codes and field names are stable. Sentences are not.
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub schema: u32,
    pub command: &'static str,
    pub status: Status,
    pub exit_code: u8,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renderer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The Leno version of the app after the command.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub actions: Vec<Action>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    questions: Vec<Question>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Error>,
    /// Above the list of actions.
    #[serde(skip)]
    pub head: String,
    /// Below the messages. Left out of a dry run.
    #[serde(skip)]
    pub done: String,
}

impl Report {
    pub fn new(command: &'static str) -> Self {
        Self {
            schema: 1,
            command,
            ..Self::default()
        }
    }

    pub fn failed(command: &'static str, failure: &Failure) -> Self {
        let mut report = Self::new(command);
        report.exit_code = failure.exit();
        report.status = if failure.questions.is_empty() {
            Status::Failed
        } else {
            Status::NeedsAnswer
        };
        report.questions.clone_from(&failure.questions);
        report.error = Some(Error {
            code: failure.code,
            message: failure.message.clone(),
            hint: failure.hints.join("\n"),
        });
        report
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default() + "\n"
    }

    pub fn text(&self) -> String {
        let mut parts = vec![
            self.head.trim_end().to_owned(),
            table(&self.actions),
            self.messages.join("\n"),
        ];
        let writes = self.status != Status::Nothing;
        parts.push(if self.dry_run && writes {
            "Dry run. Nothing was written.".to_owned()
        } else {
            self.done.trim_end().to_owned()
        });
        parts.retain(|part| !part.is_empty());
        parts.join("\n\n") + "\n"
    }
}

pub fn failure(failure: &Failure) -> String {
    let mut text = format!("error: {}\n", failure.message);
    for hint in &failure.hints {
        let _ = writeln!(text, "  {hint}");
    }
    text
}

fn table(actions: &[Action]) -> String {
    let place = |action: &Action| match action.lines.first() {
        Some(line) => format!("{}:{line}", action.path),
        None => action.path.clone(),
    };
    let verbs = actions
        .iter()
        .map(|action| action.verb.text().len())
        .max()
        .unwrap_or(0);
    let paths = actions
        .iter()
        .filter(|action| action.detail.is_some())
        .map(|action| place(action).len())
        .max()
        .unwrap_or(0);
    let mut text = String::new();
    for action in actions {
        let detail = action.detail.as_deref().unwrap_or_default();
        let line = format!(
            "  {:verbs$}  {:paths$}   {detail}",
            action.verb.text(),
            place(action)
        );
        text.push_str(line.trim_end());
        text.push('\n');
    }
    text.trim_end().to_owned()
}

/// `a`, `a and b`, `a, b and c`.
pub fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [only] => (*only).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// `GPUI`, `Rune`.
pub fn title(renderer: &str) -> &str {
    match renderer {
        "gpui" => "GPUI",
        "rune" => "Rune",
        other => other,
    }
}
