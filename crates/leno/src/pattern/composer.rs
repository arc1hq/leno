#![doc = include_str!("../../docs/composer.md")]

#[cfg(test)]
mod tests;

/// How far an attached file is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Upload {
    /// It can go with the message.
    #[default]
    Done,
    Running,
    Failed,
}

/// Why a message is not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Refusal {
    Disabled,
    /// The app still answers the last message.
    Answering,
    Uploading,
    /// A file failed. It has to be tried again or removed.
    Failed,
    /// There is neither text nor a file.
    Empty,
}

impl Refusal {
    /// What to tell someone who tried to send, in English. `None` when it is plain to
    /// see. Match on the refusal for your own words.
    pub const fn explain(self) -> Option<&'static str> {
        match self {
            Self::Disabled | Self::Empty => None,
            Self::Answering => Some("Wait for the answer, or stop it"),
            Self::Uploading => Some("Wait for the files to upload"),
            Self::Failed => Some("Try the failed file again, or remove it"),
        }
    }
}

/// What a press of the button at the end of the message does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    Send,
    Stop,
}

/// A message before it is sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Draft<'a> {
    /// The text, in which a token counts as a letter.
    pub text: &'a str,
    /// One for each attached file.
    pub files: &'a [Upload],
    /// The app answers the last message, and the button stops it.
    pub answering: bool,
    pub disabled: bool,
}

impl Draft<'_> {
    /// Whether the message may be sent now. Ask again on every attempt, whether it comes
    /// from a key or the button.
    pub fn check(&self) -> Result<(), Refusal> {
        if self.disabled {
            Err(Refusal::Disabled)
        } else if self.answering {
            Err(Refusal::Answering)
        } else if self.files.contains(&Upload::Failed) {
            Err(Refusal::Failed)
        } else if self.files.contains(&Upload::Running) {
            Err(Refusal::Uploading)
        } else if self.text.trim().is_empty() && self.files.is_empty() {
            Err(Refusal::Empty)
        } else {
            Ok(())
        }
    }

    /// What the button does when pressed. `clicks` counts the presses in a row at one
    /// spot, and is 0 for a key. The button may change with the first click of a double
    /// click, so the second one does nothing.
    pub fn press(&self, clicks: usize) -> Option<Press> {
        if clicks > 1 || self.disabled {
            None
        } else if self.answering {
            Some(Press::Stop)
        } else {
            self.check().is_ok().then_some(Press::Send)
        }
    }
}
