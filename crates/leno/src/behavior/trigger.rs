// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/trigger.md")]

use std::ops::Range;

/// What an inline object such as a token reads as in text.
pub const OBJECT: char = '\u{fffc}';

/// Where a trigger may stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Boundary {
    /// At the very start of the text, so a space before it escapes it.
    Start,
    /// At the start of a line.
    Line,
    /// At the start, or after whitespace, an opening bracket or quote, or a token.
    #[default]
    Word,
    Anywhere,
}

impl Boundary {
    fn allows(self, before: &str) -> bool {
        let Some(last) = before.chars().next_back() else {
            return true;
        };
        match self {
            Boundary::Start => false,
            Boundary::Line => last == '\n',
            Boundary::Word => last.is_whitespace() || "([{<\"'“‘«（「『【\u{fffc}".contains(last),
            Boundary::Anywhere => true,
        }
    }
}

/// A trigger and the query it accepts.
#[derive(Clone, Debug)]
pub struct Rule {
    /// The text that starts a match, such as `@` or `[[`.
    pub text: String,
    pub boundary: Boundary,
    /// How many words a query may have. With one, a space ends it.
    pub words: usize,
    /// The longest query, in characters.
    pub max_chars: usize,
    /// Whether a query may contain this character. Spaces follow `words`.
    pub accepts: fn(char) -> bool,
}

impl Rule {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            boundary: Boundary::default(),
            words: 1,
            max_chars: 50,
            accepts: is_name_char,
        }
    }

    #[must_use]
    pub fn boundary(mut self, boundary: Boundary) -> Self {
        self.boundary = boundary;
        self
    }

    #[must_use]
    pub fn words(mut self, words: usize) -> Self {
        self.words = words;
        self
    }

    #[must_use]
    pub fn max_chars(mut self, max_chars: usize) -> Self {
        self.max_chars = max_chars;
        self
    }

    #[must_use]
    pub fn accepts(mut self, accepts: fn(char) -> bool) -> Self {
        self.accepts = accepts;
        self
    }

    /// The length of the trigger at the start of `text`, if it is there.
    fn opens(&self, text: &str) -> Option<usize> {
        let mut rest = text.chars();
        let here = self
            .text
            .chars()
            .all(|want| rest.next().map(plain) == Some(plain(want)));
        (here && !self.text.is_empty()).then(|| text.len() - rest.as_str().len())
    }

    fn takes(&self, query: &str) -> bool {
        if query.chars().count() > self.max_chars || query.starts_with(char::is_whitespace) {
            return false;
        }
        let mut words = 1;
        let mut after_space = false;
        for c in query.chars().map(plain) {
            let space = c == ' ';
            if space {
                if self.words <= 1 || after_space {
                    return false;
                }
                words += 1;
            } else if !(self.accepts)(c) {
                return false;
            }
            after_space = space;
        }
        words - usize::from(after_space) <= self.words
    }

    fn continues(&self, c: char) -> bool {
        self.text.chars().any(|t| plain(t) == c)
            || (c == ' ' && self.words > 1)
            || (self.accepts)(c)
    }
}

/// The characters a query accepts by default: letters with their marks, digits,
/// `_`, `-` and `.`.
pub fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.') || is_mark(c)
}

/// Marks that `char::is_alphanumeric` leaves out, in the scripts whose names
/// need them.
fn is_mark(c: char) -> bool {
    matches!(c,
        '\u{300}'..='\u{36f}' | '\u{483}'..='\u{489}'
        | '\u{591}'..='\u{5bd}' | '\u{5bf}' | '\u{5c1}'..='\u{5c2}' | '\u{5c4}'..='\u{5c5}'
        | '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6dc}'
        | '\u{900}'..='\u{963}' | '\u{971}'..='\u{df3}' | '\u{e31}'..='\u{e3a}'
        | '\u{e47}'..='\u{e4e}' | '\u{eb1}'..='\u{ece}' | '\u{1037}'..='\u{103e}'
        | '\u{17b4}'..='\u{17d3}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}'
        | '\u{200c}'..='\u{200d}' | '\u{3099}'..='\u{309a}' | '\u{fe00}'..='\u{fe0f}'
        | '\u{fe20}'..='\u{fe2f}')
}

/// Full-width forms that an input method commits for a trigger.
fn plain(c: char) -> char {
    match c {
        '＠' => '@',
        '＃' => '#',
        '／' => '/',
        '＋' => '+',
        '：' => ':',
        '［' => '[',
        other => other,
    }
}

/// How many bytes the pairs have in common before the first that differs.
fn shared(pairs: &mut dyn Iterator<Item = (char, char)>) -> usize {
    pairs
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum()
}

/// A replacement of a byte range. The range is from before the edit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
}

impl Edit {
    /// The edit that turned `before` into `after` and left the caret at `caret`.
    /// Among repeated characters, only the caret tells where the edit was.
    pub fn ending_at(before: &str, after: &str, caret: usize) -> Self {
        let placed = || {
            let (new, rest) = after.split_at_checked(caret)?;
            let old = before.strip_suffix(rest)?;
            let start = shared(&mut old.chars().zip(new.chars()));
            Some(Self {
                range: start..old.len(),
                text: new[start..].to_owned(),
            })
        };
        let smallest = Self::between(before, after);
        // A longer edit means that the caret was put elsewhere, as undo does.
        placed()
            .filter(|edit| edit.text.len() == smallest.text.len())
            .unwrap_or(smallest)
    }

    /// The smallest edit that turns `before` into `after`. If the field also
    /// reports its caret, [`Edit::ending_at`] is exact.
    pub fn between(before: &str, after: &str) -> Self {
        let start = shared(&mut before.chars().zip(after.chars()));
        let (old, new) = (&before[start..], &after[start..]);
        let end = shared(&mut old.chars().rev().zip(new.chars().rev()));
        Self {
            range: start..before.len() - end,
            text: new[..new.len() - end].to_owned(),
        }
    }

    /// Where the inserted text ends, which is where the caret goes.
    pub fn end(&self) -> usize {
        self.range.start + self.text.len()
    }

    /// Returns `false` and changes nothing if the range does not fit `text`.
    pub fn apply(&self, text: &mut String) -> bool {
        let fits = text.get(self.range.clone()).is_some();
        if fits {
            text.replace_range(self.range.clone(), &self.text);
        }
        fits
    }
}

/// A trigger and the query after it, up to the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    /// Which of the rules matched.
    pub rule: usize,
    /// From the start of the trigger to the caret.
    pub range: Range<usize>,
    pub query: String,
}

impl Match {
    /// The edit that replaces the trigger and query with `choice` and one space.
    /// A space that already follows is taken along, so the caret ends after it.
    pub fn insert(&self, text: &str, choice: &str) -> Edit {
        let spaced = text
            .get(self.range.end..)
            .is_some_and(|rest| rest.starts_with(' '));
        Edit {
            range: self.range.start..self.range.end + usize::from(spaced),
            text: format!("{choice} "),
        }
    }
}

/// The match that ends at `caret`, if any. The trigger nearest to it wins.
pub fn find(text: &str, caret: usize, rules: &[Rule]) -> Option<Match> {
    let before = text.get(..caret)?;
    let reach = |rule: &Rule| rule.max_chars.saturating_add(rule.text.chars().count());
    let limit = rules.iter().map(reach).max()?;
    for (start, c) in before.char_indices().rev().take(limit) {
        for (index, rule) in rules.iter().enumerate() {
            let Some(len) = rule.opens(&before[start..]) else {
                continue;
            };
            let query = &before[start + len..];
            if rule.takes(query) && rule.boundary.allows(&before[..start]) {
                return Some(Match {
                    rule: index,
                    range: start..caret,
                    query: query.to_owned(),
                });
            }
        }
        if !rules.iter().any(|rule| rule.continues(plain(c))) {
            return None;
        }
    }
    None
}

/// What a button has to type at `caret` to start `rule` there: the trigger, with
/// a space before it if it needs one. `None` where the trigger cannot stand.
pub fn insertion(text: &str, caret: usize, rules: &[Rule], rule: usize) -> Option<String> {
    let before = text.get(..caret)?;
    let trigger = &rules.get(rule)?.text;
    ["", " "].into_iter().find_map(|space| {
        let typed = format!("{before}{space}{trigger}");
        find(&typed, typed.len(), rules)
            .is_some_and(|found| found.rule == rule)
            .then(|| format!("{space}{trigger}"))
    })
}

/// Where a trigger stands in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    rule: usize,
    trigger: Range<usize>,
}

impl Place {
    fn of(found: &Match) -> Self {
        let start = found.range.start;
        Self {
            rule: found.rule,
            trigger: start..found.range.end - found.query.len(),
        }
    }

    /// Where the trigger is after `edit`, or `None` if the edit touched it.
    fn after(self, edit: &Edit) -> Option<Self> {
        let Range { start, end } = self.trigger;
        if edit.range.end <= start {
            let start = start - edit.range.len() + edit.text.len();
            let end = end - edit.range.len() + edit.text.len();
            return Some(Self {
                trigger: start..end,
                ..self
            });
        }
        (edit.range.start >= end).then_some(self)
    }
}

/// Follows the edits and the caret of one text field.
#[derive(Clone, Debug, Default)]
pub struct Trigger {
    rules: Vec<Rule>,
    active: Option<Match>,
    dismissed: Vec<Place>,
    /// A trigger that the next edit writes as part of a choice.
    chosen: Option<(usize, usize)>,
}

impl Trigger {
    pub fn new(rules: impl Into<Vec<Rule>>) -> Self {
        Self {
            rules: rules.into(),
            ..Self::default()
        }
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The match to show suggestions for.
    pub fn active(&self) -> Option<&Match> {
        self.active.as_ref()
    }

    /// Follow an edit. `text` is the text after it and `caret` is `None` while a
    /// range is selected. Only an edit by the user opens a match. Undo, other
    /// people and the app do not. Returns whether the match changed.
    pub fn edited(&mut self, edit: &Edit, text: &str, caret: Option<usize>, by_user: bool) -> bool {
        let places = std::mem::take(&mut self.dismissed);
        self.dismissed = places.into_iter().filter_map(|p| p.after(edit)).collect();
        if let Some((rule, start)) = self.chosen.take()
            && edit.range.start == start
            && let Some(len) = text.get(start..).and_then(|t| self.rules[rule].opens(t))
        {
            self.dismissed.push(Place {
                rule,
                trigger: start..start + len,
            });
        }
        let was = self
            .active
            .as_ref()
            .and_then(|active| Place::of(active).after(edit));
        let found = self.find(text, caret).filter(|found| {
            let place = Place::of(found);
            let touched = edit.range.start <= found.range.end && edit.end() >= found.range.start;
            !self.dismissed.contains(&place)
                && ((by_user && touched) || was.as_ref() == Some(&place))
        });
        self.show(found)
    }

    /// Follow the caret when no text changed. A match closes once the caret
    /// leaves it, and a caret that enters one does not open it.
    pub fn moved(&mut self, text: &str, caret: Option<usize>) -> bool {
        let Some(active) = &self.active else {
            return false;
        };
        let place = Place::of(active);
        let found = self
            .find(text, caret)
            .filter(|found| Place::of(found) == place);
        self.show(found)
    }

    /// Open the match at the caret, even one that was dismissed.
    pub fn open(&mut self, text: &str, caret: usize) -> bool {
        let Some(found) = self.find(text, Some(caret)) else {
            return false;
        };
        let place = Place::of(&found);
        self.dismissed.retain(|dismissed| *dismissed != place);
        self.active = Some(found);
        true
    }

    /// Close the match for good, as Escape does. It stays closed until its
    /// trigger is deleted or typed again.
    pub fn dismiss(&mut self) -> bool {
        let Some(active) = self.active.take() else {
            return false;
        };
        self.dismissed.push(Place::of(&active));
        true
    }

    /// End the match for a choice, and return what it replaces. If the next edit
    /// writes text with a trigger in its place, such as `@Ada`, typing on after it
    /// does not open the match again.
    pub fn pick(&mut self) -> Option<Match> {
        let active = self.active.take()?;
        self.chosen = Some((active.rule, active.range.start));
        Some(active)
    }

    /// End the match without a choice, as when the field loses focus.
    pub fn take(&mut self) -> Option<Match> {
        self.active.take()
    }

    /// End the match and return the edit that writes `choice` as text. Typing on
    /// after it does not open the match again.
    pub fn choose(&mut self, text: &str, choice: &str) -> Option<Edit> {
        Some(self.pick()?.insert(text, choice))
    }

    fn find(&self, text: &str, caret: Option<usize>) -> Option<Match> {
        find(text, caret?, &self.rules)
    }

    fn show(&mut self, found: Option<Match>) -> bool {
        let changed = self.active != found;
        self.active = found;
        changed
    }
}

#[cfg(test)]
mod tests;
