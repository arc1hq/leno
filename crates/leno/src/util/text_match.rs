// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use super::fuzzy::{fold, fold_char};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Contains,
    StartsWith,
    Fuzzy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment<'a> {
    pub text: &'a str,
    pub matched: bool,
}

pub fn ranges(text: &str, query: &str, mode: Mode) -> Vec<Range<usize>> {
    let query = fold(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    let mut normalized = String::new();
    let mut source = Vec::new();
    for (offset, c) in text.char_indices() {
        let before = normalized.len();
        fold_char(&mut normalized, c);
        let end = offset + c.len_utf8();
        if normalized.len() == before {
            if let Some((_, last)) = source.last_mut() {
                *last = end;
            }
        } else {
            source.extend(std::iter::repeat_n(
                (offset, end),
                normalized.len() - before,
            ));
        }
    }
    let mut matches = Vec::<Range<usize>>::new();
    let mut mark = |a: usize, b: usize| {
        let start = source[a].0;
        let end = source[b - 1].1;
        if let Some(last) = matches.last_mut()
            && start <= last.end
        {
            last.end = end;
        } else {
            matches.push(start..end);
        }
    };
    let start = match mode {
        Mode::StartsWith => {
            let rest = normalized.trim_start_matches(|c: char| c <= ' ');
            rest.starts_with(&query)
                .then_some(normalized.len() - rest.len())
        }
        Mode::Contains => normalized.find(&query),
        Mode::Fuzzy => normalized
            .match_indices(&query)
            .map(|(index, _)| index)
            .min_by_key(|&index| {
                index != 0 && !normalized[..index].ends_with(|c: char| " -_/.:,()[]@#".contains(c))
            }),
    };
    if let Some(start) = start {
        mark(start, start + query.len());
    } else if mode == Mode::Fuzzy {
        let mut cursor = 0;
        for c in query.chars().filter(|&c| c != ' ') {
            let Some(delta) = normalized[cursor..].find(c) else {
                return Vec::new();
            };
            let at = cursor + delta;
            cursor = at + c.len_utf8();
            mark(at, cursor);
        }
    }
    matches
}

pub fn segments<'a>(text: &'a str, ranges: &[Range<usize>]) -> Vec<Segment<'a>> {
    let mut cursor = 0;
    let mut parts = Vec::new();
    for range in ranges {
        let Some(matched) = text.get(range.clone()) else {
            continue;
        };
        if range.start < cursor || matched.is_empty() {
            continue;
        }
        if cursor < range.start {
            parts.push(Segment {
                text: &text[cursor..range.start],
                matched: false,
            });
        }
        parts.push(Segment {
            text: matched,
            matched: true,
        });
        cursor = range.end;
    }
    if cursor < text.len() || parts.is_empty() {
        parts.push(Segment {
            text: &text[cursor..],
            matched: false,
        });
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offsets_are_utf8_boundaries_even_when_a_letter_expands() {
        let text = "↑ Straße  Éditer";
        let parts = segments(text, &ranges(text, "sse", Mode::Contains));
        assert_eq!(
            parts[1],
            Segment {
                text: "ße",
                matched: true
            }
        );
        let text = "↑ Éditer";
        let spans = ranges(text, "edr", Mode::Fuzzy);
        assert_eq!(&text[spans[0].clone()], "Éd");
        assert_eq!(&text[spans[1].clone()], "r");
        let text = "Pushup up";
        assert_eq!(ranges(text, "up", Mode::Fuzzy), vec![7..9]);
        assert_eq!(ranges(text, "up", Mode::StartsWith), []);
    }
}
