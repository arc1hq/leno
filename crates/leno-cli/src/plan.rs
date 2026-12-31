//! What a command would do. It is printed, or applied. Both use this list.

use std::path::PathBuf;

use serde::Serialize;

pub struct Write {
    pub root: PathBuf,
    /// Below `root`, with `/`.
    pub path: String,
    /// The same file, as the user would type it.
    pub shown: String,
    /// What was there while planning. `None`: nothing.
    pub before: Option<Vec<u8>>,
    /// `None`: delete it.
    pub after: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verb {
    Create,
    Replace,
    Merge,
    Conflict,
    Edit,
    /// Listed, but not written.
    Keep,
}

impl Verb {
    pub fn text(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Replace => "replace",
            Self::Merge => "merge",
            Self::Conflict => "conflict",
            Self::Edit => "edit",
            Self::Keep => "keep",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Action {
    #[serde(rename = "action")]
    pub verb: Verb,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Where each conflict starts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<usize>,
}

impl Action {
    pub fn new(verb: Verb, path: impl Into<String>) -> Self {
        Self {
            verb,
            path: path.into(),
            item: None,
            detail: None,
            lines: Vec::new(),
        }
    }

    #[must_use]
    pub fn item(mut self, name: &str) -> Self {
        self.item = Some(name.to_owned());
        self
    }

    #[must_use]
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = Some(text.into()).filter(|text: &String| !text.is_empty());
        self
    }
}

#[derive(Default)]
pub struct Plan {
    pub writes: Vec<Write>,
    pub actions: Vec<Action>,
    /// Things to know. Shown below the list.
    pub messages: Vec<String>,
}

impl Plan {
    /// The only way to add a write, so none can be missing from the printed list.
    pub fn write(&mut self, write: Write, action: Action) {
        if write.before != write.after {
            self.writes.push(write);
            self.actions.push(action);
        }
    }

    pub fn keep(&mut self, action: Action) {
        self.actions.push(action);
    }

    pub fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !self.messages.contains(&text) {
            self.messages.push(text);
        }
    }
}
