//! Why a command stopped. Nothing was changed when one of these is returned.

use serde::Serialize;

pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug)]
pub struct Failure {
    /// Stable, for programs.
    pub code: &'static str,
    pub message: String,
    /// What to do about it, one line each.
    pub hints: Vec<String>,
    /// Not empty: an answer is missing, and the exit code is 4.
    pub questions: Vec<Question>,
}

/// A question, with the flags that answer it when nobody can.
#[derive(Clone, Debug, Serialize)]
pub struct Question {
    pub code: &'static str,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub answers: Vec<Answer>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Answer {
    pub flag: String,
    pub effect: String,
    /// The whole command.
    pub run: String,
}

impl Failure {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            hints: Vec::new(),
            questions: Vec::new(),
        }
    }

    #[must_use]
    pub fn hint(mut self, line: impl Into<String>) -> Self {
        self.hints.push(line.into());
        self
    }

    pub fn unanswered(questions: Vec<Question>) -> Self {
        let message = questions
            .iter()
            .map(|question| question.text.as_str())
            .collect::<Vec<_>>()
            .join("\n  ");
        let mut runs: Vec<(&str, &str)> = Vec::new();
        for answer in questions.iter().flat_map(|question| &question.answers) {
            if !runs.contains(&(&answer.effect, &answer.run)) {
                runs.push((&answer.effect, &answer.run));
            }
        }
        let width = runs
            .iter()
            .map(|(effect, _)| effect.len())
            .max()
            .unwrap_or(0)
            + 1;
        let hints = runs
            .iter()
            .map(|(effect, run)| format!("{:width$}  {run}", format!("{effect}:")))
            .collect();
        Self {
            code: "needs_answer",
            message,
            hints,
            questions,
        }
    }

    pub fn exit(&self) -> u8 {
        if self.questions.is_empty() { 1 } else { 4 }
    }
}

/// Text from files and folders may hold escape codes. Terminals must not see them.
pub fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}
