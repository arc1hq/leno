// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use std::ops::RangeInclusive;

const MARKS: RangeInclusive<char> = '\u{300}'..='\u{36f}';

const TABLE: &[(&str, &str)] = &[
    ("àáâãäåāăąǎǟǡǻȁȃȧḁạảấầẩẫậắằẳẵặ", "a"),
    ("ḃḅḇ", "b"),
    ("çćĉċčḉ", "c"),
    ("ďđðḋḍḏḑḓ", "d"),
    ("èéêëēĕėęěȅȇȩḕḗḙḛḝẹẻẽếềểễệ", "e"),
    ("ḟ", "f"),
    ("ĝğġģǧǵḡ", "g"),
    ("ĥħȟḣḥḧḩḫẖ", "h"),
    ("ìíîïĩīĭįıǐȉȋḭḯỉị", "i"),
    ("ĵǰ", "j"),
    ("ķǩḱḳḵ", "k"),
    ("ĺļľŀłḷḹḻḽ", "l"),
    ("ḿṁṃ", "m"),
    ("ñńņňŉŋǹṅṇṉṋ", "n"),
    ("òóôõöøōŏőơǒǫǭȍȏȫȭȯȱṍṏṑṓọỏốồổỗộớờởỡợ", "o"),
    ("ṕṗ", "p"),
    ("ŕŗřȑȓṙṛṝṟ", "r"),
    ("śŝşšșṡṣṥṧṩ", "s"),
    ("ţťŧțṫṭṯṱẗ", "t"),
    ("ùúûüũūŭůűųưǔǖǘǚǜȕȗṳṵṷṹṻụủứừửữự", "u"),
    ("ṽṿ", "v"),
    ("ŵẁẃẅẇẉẘ", "w"),
    ("ẋẍ", "x"),
    ("ýÿŷȳẏẙỳỵỷỹ", "y"),
    ("źżžẑẓẕ", "z"),
    ("ß", "ss"),
    ("æ", "ae"),
    ("œ", "oe"),
    ("þ", "th"),
    ("ĳ", "ij"),
    ("ά", "α"),
    ("έ", "ε"),
    ("ή", "η"),
    ("ΐίϊ", "ι"),
    ("ό", "ο"),
    ("ΰϋύ", "υ"),
    ("ώ", "ω"),
    ("ѓ", "г"),
    ("ѐё", "е"),
    ("йѝ", "и"),
    ("ќ", "к"),
    ("ў", "у"),
    ("ї", "і"),
];

/// The words of a text whose symbols join them, so "Wi-Fi" is "wifi".
/// Digits stay apart, as "1.5" is not "15".
fn joined(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    let mut digit = false;
    while let Some(letter) = letters.next() {
        let symbol = !letter.is_alphanumeric() && !letter.is_whitespace();
        if symbol && !MARKS.contains(&letter) {
            let between = digit && letters.peek().is_some_and(|next| next.is_numeric());
            kept.extend(between.then_some(' '));
        } else {
            kept.push(letter);
        }
        digit = letter.is_numeric();
    }
    words(&kept)
}

pub fn words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let letters = text.chars().flat_map(char::to_lowercase);
    for letter in letters.filter(|letter| !MARKS.contains(letter)) {
        if letter.is_alphanumeric() {
            push_bare(&mut out, letter);
        } else if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn push_bare(out: &mut String, letter: char) {
    if letter.is_ascii() {
        out.push(letter);
        return;
    }
    match TABLE.iter().find(|(from, _)| from.contains(letter)) {
        Some((_, to)) => out.push_str(to),
        None => out.push(letter),
    }
}

pub const EXACT: u32 = 100_000;
pub const PREFIX: u32 = 90_000;
pub const WORD_START: u32 = 80_000;
/// The first letters of the words, so `nf` finds "New file".
pub const INITIALS: u32 = 70_000;
pub const SUBSTRING: u32 = 60_000;
/// Words of the query found across the label, keywords and context.
pub const SPREAD: u32 = 50_000;
pub const TYPO: u32 = 40_000;
/// One letter inside a word, which says little.
pub const LETTER: u32 = 20_000;
pub const NONE: u32 = 0;

const KEYWORD: u32 = 90;
const CONTEXT: u32 = 70;
const WHOLE: u32 = 100;

const LEAST_TYPO: usize = 4;
const LEAST_SUBSTRING: usize = 2;
/// Puts "Visual C++" before "C" for `c++`, although "C" is all of its words.
const LITERAL: u32 = 25_000;
/// From here on scripts write words without spaces, so one letter can be a word.
const UNSPACED: char = '\u{2e80}';

#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target<'a> {
    pub label: &'a str,
    pub keywords: &'a [&'a str],
    pub context: Option<&'a str>,
}

impl<'a> Target<'a> {
    pub fn label(label: &'a str) -> Target<'a> {
        Target {
            label,
            keywords: &[],
            context: None,
        }
    }

    pub fn keywords(self, keywords: &'a [&'a str]) -> Target<'a> {
        Target { keywords, ..self }
    }

    pub fn context(self, context: &'a str) -> Target<'a> {
        Target {
            context: Some(context),
            ..self
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    words: String,
    joined: String,
    literal: String,
}

impl Query {
    pub fn of(text: &str) -> Query {
        Query {
            words: words(text),
            joined: joined(text),
            literal: fold(text.trim()),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.literal.is_empty()
    }

    pub fn score(&self, target: Target<'_>) -> u32 {
        if self.is_empty() {
            return NONE;
        }
        if self.words.is_empty() {
            return self.symbols(target);
        }
        let label = words(target.label);
        let keywords: Vec<String> = target.keywords.iter().map(|text| words(text)).collect();
        let context = target.context.map(words);
        let mut best = self.field(&label).max(self.join(target.label));
        if best > NONE && self.has_symbols() && self.stands_in(target.label) {
            best += LITERAL;
        }
        for (keyword, text) in keywords.iter().zip(target.keywords) {
            let score = self.field(keyword).max(self.join(text));
            best = best.max(score * KEYWORD / WHOLE);
        }
        if let Some(context) = &context {
            let within = format!("{context} {label}");
            best = best.max(self.field(&within) * CONTEXT / WHOLE);
        }
        if best < SPREAD && self.words.contains(' ') {
            let fields = keywords.iter().chain(&context).chain([&label]);
            let held: Vec<&str> = fields.flat_map(|field| field.split(' ')).collect();
            if self.tokens().all(|token| starts(token, &held)) {
                best = SPREAD;
            }
        }
        best
    }

    /// A query such as `#` has no words, so look for it as it stands.
    fn symbols(&self, target: Target<'_>) -> u32 {
        let holds = |text: &str| fold(text).contains(&self.literal);
        if holds(target.label) {
            SUBSTRING
        } else if target.keywords.iter().any(|text| holds(text)) {
            SUBSTRING * KEYWORD / WHOLE
        } else {
            NONE
        }
    }

    /// Whether the query, symbols and all, starts a word of the text.
    fn stands_in(&self, text: &str) -> bool {
        let text = fold(text);
        let free = self.literal.starts_with(|c: char| !c.is_alphanumeric());
        text.match_indices(&self.literal)
            .any(|(at, _)| free || !text[..at].ends_with(char::is_alphanumeric))
    }

    fn has_symbols(&self) -> bool {
        let symbol = |c: char| !c.is_alphanumeric() && !c.is_whitespace();
        self.literal.contains(symbol)
    }

    pub fn finds(&self, target: Target<'_>) -> bool {
        self.is_empty() || self.score(target) > NONE
    }

    pub fn rank<T>(
        &self,
        items: impl IntoIterator<Item = T>,
        target: impl Fn(&T) -> Target<'_>,
    ) -> Vec<T> {
        if self.is_empty() {
            return items.into_iter().collect();
        }
        let mut scored: Vec<(u32, T)> = items
            .into_iter()
            .map(|item| (self.score(target(&item)), item))
            .filter(|(score, _)| *score > NONE)
            .collect();
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        scored.into_iter().map(|(_, item)| item).collect()
    }

    pub fn any_in(&self, text: &str) -> bool {
        let text = words(text);
        let held: Vec<&str> = text.split(' ').collect();
        self.tokens().any(|token| close(token, &held))
    }

    pub fn within(&self, text: &str) -> bool {
        words(text).contains(&self.words)
    }

    fn tokens(&self) -> impl Iterator<Item = &str> {
        tokens(&self.words)
    }

    fn field(&self, field: &str) -> u32 {
        field_score(&self.words, field)
    }

    /// Match past the symbols inside words, so `wifi` finds "Wi-Fi".
    fn join(&self, text: &str) -> u32 {
        let symbol = |c: char| !c.is_alphanumeric() && !c.is_whitespace();
        if self.has_symbols() || text.contains(symbol) {
            field_score(&self.joined, &joined(text))
        } else {
            NONE
        }
    }
}

fn field_score(query: &str, field: &str) -> u32 {
    if field.is_empty() {
        return NONE;
    }
    if field == query {
        return EXACT;
    }
    if field.starts_with(query) {
        return PREFIX;
    }
    let held: Vec<&str> = field.split(' ').collect();
    if tokens(query).all(|token| starts(token, &held)) {
        return WORD_START;
    }
    let long = query.chars().count() >= LEAST_SUBSTRING;
    if long && initials(query, &held) {
        return INITIALS;
    }
    if (long || query.starts_with(|c| c >= UNSPACED)) && field.contains(query) {
        return SUBSTRING;
    }
    if tokens(query).all(|token| close(token, &held)) {
        return TYPO;
    }
    if !long && field.contains(query) {
        return LETTER;
    }
    NONE
}

fn tokens(words: &str) -> impl Iterator<Item = &str> {
    words.split(' ').filter(|token| !token.is_empty())
}

fn starts(token: &str, held: &[&str]) -> bool {
    held.iter().any(|word| word.starts_with(token))
}

fn initials(query: &str, held: &[&str]) -> bool {
    let mut firsts = held.iter().filter_map(|word| word.chars().next());
    query.chars().all(|letter| firsts.next() == Some(letter))
}

fn close(token: &str, held: &[&str]) -> bool {
    starts(token, held) || held.iter().any(|word| typo_of(token, word))
}

fn typo_of(token: &str, word: &str) -> bool {
    let token: Vec<char> = token.chars().collect();
    if token.len() < LEAST_TYPO {
        return false;
    }
    let word: Vec<char> = word.chars().collect();
    if token.starts_with(&word) {
        return false;
    }
    // The word may go on after a letter that is wrong, missing or extra.
    let shorter = (token.len() - 1).max(LEAST_TYPO);
    let starts = (shorter..=token.len() + 1).filter_map(|len| word.get(..len));
    let mut starts = starts.chain([word.as_slice()]);
    starts.any(|start| within_one_edit(&token, start))
}

fn within_one_edit(a: &[char], b: &[char]) -> bool {
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let same = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[same..], &b[same..]);
    match (a, b) {
        ([], []) => true,
        ([_, rest @ ..], _) if a.len() > b.len() => rest == b,
        (_, [_, rest @ ..]) if a.len() < b.len() => a == rest,
        ([_, left @ ..], [_, right @ ..]) if left == right => true,
        ([first, second, left @ ..], [other, next, right @ ..]) => {
            first == next && second == other && left == right
        }
        _ => false,
    }
}

pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        fold_char(&mut out, c);
    }
    out
}

pub(super) fn fold_char(out: &mut String, c: char) {
    for letter in c.to_lowercase().filter(|c| !MARKS.contains(c)) {
        push_bare(out, letter);
    }
}

#[cfg(test)]
mod tests;
