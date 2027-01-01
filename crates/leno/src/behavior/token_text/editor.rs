// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::{Edit, Token, TokenText};
use crate::{Ms, util::undo::UndoStack};
use std::ops::Range;

/// What is selected. `head` is the end that moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn caret(at: usize) -> Self {
        Self {
            anchor: at,
            head: at,
        }
    }

    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn is_caret(self) -> bool {
        self.anchor == self.head
    }

    /// Where it is once `gone` was removed.
    fn without(self, gone: &Range<usize>) -> Self {
        Self {
            anchor: without(self.anchor, gone),
            head: without(self.head, gone),
        }
    }
}

/// Where an offset is once `gone` was removed.
fn without(at: usize, gone: &Range<usize>) -> usize {
    at - (at.min(gone.end) - at.min(gone.start))
}

/// What a deletion does to a token next to the caret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Deletion {
    #[default]
    AtOnce,
    /// Select it first, and remove it when asked again.
    SelectFirst,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input<'a> {
    Select(Selection),
    /// Typed text in place of the selection. Ends a composition with this text.
    Type(&'a str),
    /// A correction or another edit by the app, with the caret after it.
    Replace {
        range: Range<usize>,
        with: TokenText,
    },
    /// A choice from a menu. A space follows it, and the caret goes after that.
    Insert {
        range: Range<usize>,
        token: Token,
    },
    Paste(TokenText),
    /// Remove the selection. Take [`TokenEditor::selected`] for the clipboard first.
    Cut,
    /// Remove the selection, or the text from the caret to this offset.
    Delete {
        to: usize,
    },
    /// Drag the selection to this offset.
    Move {
        to: usize,
    },
    /// Show text that an input method is composing in place of `range`, or of the
    /// selection. The range counts only when a composition starts. `selected` is
    /// inside the composed text.
    Compose {
        range: Option<Range<usize>>,
        text: &'a str,
        selected: Option<Range<usize>>,
    },
    /// Keep the composed text.
    Commit,
    /// Drop the composed text.
    Cancel,
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Type,
    Delete,
    Paste,
    Cut,
    Move,
    Replace,
    Undo,
    Redo,
    Imperative,
}

impl Reason {
    /// Whether the user changed the text here and now, which is what opens a
    /// [`Trigger`](crate::behavior::trigger::Trigger).
    pub fn by_user(self) -> bool {
        match self {
            Reason::Type | Reason::Delete | Reason::Paste | Reason::Cut | Reason::Move => true,
            Reason::Replace | Reason::Undo | Reason::Redo | Reason::Imperative => false,
        }
    }
}

/// An edit of the text, and the tokens to announce.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub reason: Reason,
    pub edit: Edit,
    pub added: Vec<Token>,
    pub removed: Vec<Token>,
}

impl Change {
    fn new(reason: Reason, edit: Edit, before: &TokenText, after: &TokenText) -> Self {
        let missing = |from: &TokenText, other: &TokenText| {
            let gone = |token: &&Token| other.tokens.iter().all(|o| o.id != token.id);
            from.tokens.iter().filter(gone).cloned().collect()
        };
        Self {
            reason,
            edit,
            added: missing(after, before),
            removed: missing(before, after),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Snapshot {
    value: TokenText,
    selection: Selection,
}

#[derive(Clone, Debug, PartialEq)]
struct Composition {
    /// What it replaces in the text from before it.
    replaced: Range<usize>,
    text: String,
}

/// An edit on its way to the app for approval.
struct Draft {
    value: TokenText,
    selection: Selection,
    edit: Edit,
    reason: Reason,
    /// Joins the edits of this group that came right before it.
    group: Option<&'static str>,
}

/// A text with tokens, its selection, its composition and its history.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TokenEditor {
    /// The text on screen. The history holds it without the composition.
    value: TokenText,
    selection: Selection,
    history: UndoStack<Snapshot>,
    composition: Option<Composition>,
    deletion: Deletion,
    /// Where the last edit of a group left the caret.
    grouped_at: Option<usize>,
    after_space: bool,
    last_id: u64,
}

impl TokenEditor {
    pub fn new(value: impl Into<TokenText>) -> Self {
        let mut editor = Self::default();
        let value = editor.adopt(value.into());
        editor.selection = Selection::caret(value.text().len());
        editor.history.reset(Snapshot {
            value: value.clone(),
            selection: editor.selection,
        });
        editor.value = value;
        editor
    }

    #[must_use]
    pub fn deletion(mut self, deletion: Deletion) -> Self {
        self.deletion = deletion;
        self
    }

    /// The text to draw, with the composition in it.
    pub fn value(&self) -> &TokenText {
        &self.value
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// The caret, unless a range is selected or an input method is composing. Pass
    /// it to a [`Trigger`](crate::behavior::trigger::Trigger).
    pub fn caret(&self) -> Option<usize> {
        (self.selection.is_caret() && self.composition.is_none()).then_some(self.selection.head)
    }

    /// The selected part, for the clipboard.
    pub fn selected(&self) -> Option<TokenText> {
        (!self.selection.is_caret()).then(|| self.value.slice(self.selection.range()))
    }

    /// Where the composed text is.
    pub fn composing(&self) -> Option<Range<usize>> {
        let Composition { replaced, text } = self.composition.as_ref()?;
        Some(replaced.start..replaced.start + text.len())
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn on(&mut self, input: Input, now: Ms) -> Option<Change> {
        self.on_if(input, now, |_, _| true)
    }

    /// Apply an input if `accept` agrees with the text it leads to. While an input
    /// method is composing, only `Compose`, `Type`, `Commit` and `Cancel` count.
    pub fn on_if(
        &mut self,
        input: Input,
        now: Ms,
        accept: impl FnOnce(&TokenText, &Change) -> bool,
    ) -> Option<Change> {
        let draft = if self.composition.is_some() {
            self.compose(input)?
        } else if matches!(input, Input::Undo | Input::Redo) {
            return self.travel(input == Input::Undo, accept);
        } else {
            self.draft(input)?
        };
        self.commit(draft, now, accept)
    }

    fn compose(&mut self, input: Input) -> Option<Draft> {
        let Composition { replaced, text } = self.composition.clone()?;
        let text = match input {
            Input::Compose { text, selected, .. } => {
                self.show_composition(replaced, text, selected);
                return None;
            }
            Input::Type(text) => TokenText::from(text),
            Input::Commit => TokenText::from(text.as_str()),
            Input::Cancel => {
                self.restore();
                return None;
            }
            Input::Select(_)
            | Input::Replace { .. }
            | Input::Insert { .. }
            | Input::Paste(_)
            | Input::Cut
            | Input::Delete { .. }
            | Input::Move { .. }
            | Input::Undo
            | Input::Redo => return None,
        };
        Some(self.replacement(replaced, text, Reason::Type))
    }

    fn show_composition(
        &mut self,
        replaced: Range<usize>,
        text: &str,
        selected: Option<Range<usize>>,
    ) {
        let shown = TokenText::from(text);
        let text = shown.text().to_owned();
        let selected = selected.unwrap_or(text.len()..text.len());
        self.value = self.history.current().value.clone();
        self.value.replace(replaced.clone(), shown);
        self.selection = Selection {
            anchor: self.value.snap(replaced.start + selected.start),
            head: self.value.snap(replaced.start + selected.end),
        };
        self.composition = Some(Composition { replaced, text });
    }

    /// Show the text from before the composition or a refused edit.
    fn restore(&mut self) {
        let Snapshot { value, selection } = self.history.current().clone();
        self.value = value;
        if self.composition.take().is_some() {
            self.selection = selection;
        }
    }

    fn replacement(&self, range: Range<usize>, with: TokenText, reason: Reason) -> Draft {
        let mut value = self.history.current().value.clone();
        let edit = value.replace(range, with);
        Draft {
            selection: Selection::caret(edit.end()),
            value,
            edit,
            reason,
            group: None,
        }
    }

    fn draft(&mut self, input: Input) -> Option<Draft> {
        let range = self.selection.range();
        match input {
            Input::Select(Selection { anchor, head }) => {
                self.selection = Selection {
                    anchor: self.value.snap(anchor),
                    head: self.value.snap(head),
                };
                None
            }
            Input::Type(text) => {
                let word = text.contains(|c: char| !c.is_whitespace());
                if self.grouped_at != Some(range.start) || (self.after_space && word) {
                    self.history.seal();
                }
                self.after_space = text.ends_with(char::is_whitespace);
                let group = Some("type");
                let draft = self.replacement(range, text.into(), Reason::Type);
                Some(Draft { group, ..draft })
            }
            Input::Replace { range, with } => {
                let with = self.adopt(with);
                Some(self.replacement(range, with, Reason::Replace))
            }
            Input::Insert { range, token } => {
                let mut with = self.adopt(token.into());
                let range = self.value.cover(range);
                let after = self.value.text()[range.end..].chars().next();
                if after.is_none_or(|c| !c.is_whitespace()) {
                    with.push_text(" ");
                }
                let mut draft = self.replacement(range, with, Reason::Replace);
                let end = draft.edit.end() + usize::from(after == Some(' '));
                draft.selection = Selection::caret(end);
                Some(draft)
            }
            Input::Paste(with) => {
                let with = self.adopt(with);
                (!with.is_empty()).then(|| self.replacement(range, with, Reason::Paste))
            }
            Input::Cut => Some(self.replacement(range, TokenText::new(), Reason::Cut)),
            Input::Delete { to } => self.delete(to),
            Input::Move { to } => self.drag(self.value.snap(to)),
            Input::Compose {
                range: start,
                text,
                selected,
            } => {
                let replaced = self.value.cover(start.unwrap_or(range));
                self.history.current_mut().selection = self.selection;
                self.show_composition(replaced, text, selected);
                None
            }
            Input::Commit | Input::Cancel | Input::Undo | Input::Redo => None,
        }
    }

    fn delete(&mut self, to: usize) -> Option<Draft> {
        if !self.selection.is_caret() {
            let range = self.selection.range();
            return Some(self.replacement(range, TokenText::new(), Reason::Delete));
        }
        let caret = self.selection.head;
        let range = self.value.cover(caret.min(to)..caret.max(to));
        let token =
            range.len() == super::OBJECT.len_utf8() && self.value.token_at(range.start).is_some();
        if token && self.deletion == Deletion::SelectFirst {
            self.selection = Selection {
                anchor: range.start,
                head: range.end,
            };
            return None;
        }
        if self.grouped_at != Some(caret) {
            self.history.seal();
        }
        let group = (!token).then_some("delete");
        let draft = self.replacement(range, TokenText::new(), Reason::Delete);
        Some(Draft { group, ..draft })
    }

    fn drag(&self, to: usize) -> Option<Draft> {
        let range = self.selection.range();
        if (range.start..=range.end).contains(&to) {
            return None;
        }
        let mut value = self.value.clone();
        let moved = value.slice(range.clone());
        value.replace(range.clone(), TokenText::new());
        let end = value.replace(without(to, &range)..without(to, &range), moved);
        Some(Draft {
            edit: Edit::between(self.value.text(), value.text()),
            selection: Selection::caret(end.end()),
            value,
            reason: Reason::Move,
            group: None,
        })
    }

    /// Step through the history past states that look the same, which is what a
    /// token that was forgotten leaves behind.
    fn travel(
        &mut self,
        back: bool,
        accept: impl FnOnce(&TokenText, &Change) -> bool,
    ) -> Option<Change> {
        let reason = if back { Reason::Undo } else { Reason::Redo };
        let mut steps = 0;
        let change = loop {
            let Some(next) = self.step(back) else {
                break None;
            };
            steps += 1;
            if !next.is_same(&self.value) {
                let edit = Edit::between(self.value.text(), next.text());
                let change = Change::new(reason, edit, &self.value, &next);
                break accept(&next, &change).then_some(change);
            }
        };
        if change.is_none() {
            for _ in 0..steps {
                self.step(!back);
            }
            return None;
        }
        let Snapshot { value, selection } = self.history.current().clone();
        self.value = value;
        self.selection = selection;
        self.grouped_at = None;
        change
    }

    fn step(&mut self, back: bool) -> Option<TokenText> {
        let next = if back {
            self.history.undo()
        } else {
            self.history.redo()
        };
        next.map(|next| next.value.clone())
    }

    fn commit(
        &mut self,
        draft: Draft,
        now: Ms,
        accept: impl FnOnce(&TokenText, &Change) -> bool,
    ) -> Option<Change> {
        if draft.value.is_same(&self.history.current().value) {
            self.restore();
            self.selection = draft.selection;
            return None;
        }
        let before = &self.history.current().value;
        let change = Change::new(draft.reason, draft.edit, before, &draft.value);
        if !accept(&draft.value, &change) {
            self.restore();
            return None;
        }
        if self.composition.take().is_none() {
            self.history.current_mut().selection = self.selection;
        }
        self.value = draft.value;
        self.selection = draft.selection;
        let next = Snapshot {
            value: self.value.clone(),
            selection: self.selection,
        };
        match draft.group {
            Some(group) => self.history.record_in(group, next, now),
            None => self.history.record(next),
        }
        self.grouped_at = draft.group.map(|_| self.selection.head);
        Some(change)
    }

    /// Take a value from outside as a step of its own, with the caret at its end.
    /// The value it already has changes nothing.
    pub fn set(&mut self, value: impl Into<TokenText>) -> Option<Change> {
        let value = value.into();
        if value == self.history.current().value {
            return None;
        }
        self.restore();
        let value = self.adopt(value);
        let draft = Draft {
            edit: Edit::between(self.value.text(), value.text()),
            selection: Selection::caret(value.text().len()),
            value,
            reason: Reason::Imperative,
            group: None,
        };
        self.commit(draft, Ms::ZERO, |_, _| true)
    }

    /// Rewrite a token here and in the history, such as a file that finished
    /// loading. This is no edit and no step. Returns whether the text has it now.
    pub fn update(&mut self, id: u64, change: impl Fn(&mut Token)) -> bool {
        let rewrite = |value: &mut TokenText| {
            let token = value.tokens.iter_mut().find(|token| token.id == id);
            let found = token.is_some();
            if let Some(token) = token {
                change(token);
                token.id = id;
            }
            found
        };
        self.history.update(|entry| {
            rewrite(&mut entry.value);
        });
        rewrite(&mut self.value)
    }

    /// Remove a token here and from the history, such as a file that failed to
    /// load, so undo cannot bring it back. Returns whether the text had it.
    pub fn forget(&mut self, id: u64) -> bool {
        if let Some(gone) = self.history.current().value.range_of(id)
            && let Some(composition) = &mut self.composition
        {
            let Range { start, end } = composition.replaced;
            composition.replaced = without(start, &gone)..without(end, &gone);
        }
        self.history.update(|entry| {
            if let Some(gone) = entry.value.remove(id) {
                entry.selection = entry.selection.without(&gone);
            }
        });
        let gone = self.value.remove(id);
        if let Some(gone) = &gone {
            self.selection = self.selection.without(gone);
            self.grouped_at = self.grouped_at.map(|at| without(at, gone));
        }
        gone.is_some()
    }

    /// Give every token an id of its own, so a copy is another token.
    fn adopt(&mut self, mut value: TokenText) -> TokenText {
        for token in &mut value.tokens {
            self.last_id += 1;
            token.id = self.last_id;
        }
        value
    }
}
