use super::{RESET, Typeahead};
use crate::Ms;

const LABELS: [Option<&str>; 5] = [
    Some("Rename"),
    Some("Share link"),
    Some("Share summary"),
    None,
    Some("Delete"),
];

fn typed(keys: &[(char, Ms)]) -> Option<usize> {
    let mut typing = Typeahead::default();
    let mut at = None;
    for &(c, now) in keys {
        at = typing.key(c, now, &LABELS, at).or(at);
    }
    at
}

type Case<'a> = (&'static str, &'a [(char, Ms)], Option<usize>);

#[test]
fn typed_characters_build_one_prefix_until_a_pause_resets_it() {
    const SOON: Ms = Ms(RESET.0 / 2);
    const LATE: Ms = Ms(RESET.0 * 2);
    let cases: [Case; 6] = [
        (
            "one letter lands on the first row it starts",
            &[('s', Ms::ZERO)],
            Some(1),
        ),
        (
            "letters in a session match the whole prefix",
            &[
                ('s', Ms::ZERO),
                ('h', SOON),
                ('a', SOON),
                ('r', SOON),
                ('e', SOON),
                (' ', SOON),
                ('s', SOON),
            ],
            Some(2),
        ),
        (
            "the same letter again cycles",
            &[('s', Ms::ZERO), ('s', SOON)],
            Some(2),
        ),
        (
            "cycling wraps",
            &[('s', Ms::ZERO), ('s', SOON), ('s', Ms(SOON.0 * 2))],
            Some(1),
        ),
        (
            "a pause starts a new prefix from the current row",
            &[('s', Ms::ZERO), ('r', LATE)],
            Some(0),
        ),
        (
            "a row it cannot reach is skipped",
            &[('d', Ms::ZERO)],
            Some(4),
        ),
    ];
    for (name, keys, expected) in cases {
        assert_eq!(typed(keys), expected, "{name}");
    }
}

#[test]
fn doubled_prefix_precedes_cycling_and_missing_prefix_stays_active() {
    let mut typing = Typeahead::default();
    let labels = [Some("Lamp"), Some("Lock"), Some("Llama")];
    let at = typing.key('l', Ms(0), &labels, None);
    assert_eq!(typing.key('L', Ms(10), &labels, at), Some(2));
    assert_eq!(typing.key('a', Ms(11), &labels, Some(2)), Some(2));
    assert_eq!(typing.key('x', Ms(12), &labels, Some(2)), None);
    assert!(typing.running(Ms(13)));
    assert_eq!(typing.key(' ', Ms(512), &labels, None), None);
    assert!(!typing.running(Ms(512)));
}

#[test]
fn folds_diacritics_and_preserves_shortcuts_and_punctuation() {
    let mut typing = Typeahead::with_timeout(Ms(10));
    let labels = [None, Some("  Éditer"), Some("  Журнал"), Some("#one")];
    assert_eq!(typing.key('e', Ms(1), &labels, None), Some(1));
    assert_eq!(typing.key('ж', Ms(11), &labels, Some(1)), Some(2));
    assert_eq!(typing.key('#', Ms(22), &labels, Some(2)), Some(3));
    assert_eq!(typing.key('é', Ms(33), &labels, Some(usize::MAX)), Some(1));
}
