use super::{Query, Target, words};

#[test]
fn a_query_scores_a_row() {
    let row = |label, keywords, context| Target {
        label,
        keywords,
        context,
    };
    let cases = [
        ("Théme", row("Theme", &[], None), 100_000),
        ("remind", row("Reminder sound", &[], None), 90_000),
        ("sound", row("Reminder sound", &[], None), 80_000),
        ("sou rem", row("Reminder sound", &[], None), 80_000),
        ("minder", row("Reminder sound", &[], None), 60_000),
        ("m", row("Reminder", &[], None), 20_000),
        ("remidner", row("Reminder sound", &[], None), 40_000),
        ("remnder", row("Reminder", &[], None), 40_000),
        ("remx", row("Reminder", &[], None), 40_000),
        ("rex", row("Reminder", &[], None), 0),
        ("sami", row("Sam Rivera", &[], None), 0),
        ("dark mode", row("Theme", &["dark mode"], None), 90_000),
        (
            "recording micro",
            row("Microphone", &[], Some("Recording")),
            63_000,
        ),
        (
            "calendar",
            row("Calls", &["calendar sync"], Some("Calendar")),
            81_000,
        ),
        ("  ", row("Theme", &[], None), 0),
        ("nguyen", row("1:1 with Nguyễn", &[], None), 80_000),
        (
            "example.com",
            row("Sasha", &["sasha@example.com"], None),
            72_000,
        ),
        ("lukasz", row("Łukasz Ørsted", &[], None), 90_000),
        ("nf", row("New file", &[], None), 70_000),
        ("nfo", row("New file", &[], None), 0),
        (
            "theme dark",
            row("Change theme", &["dark light"], None),
            50_000,
        ),
        ("theme blue", row("Change theme", &["dark light"], None), 0),
        ("c++", row("C++", &[], None), 125_000),
        ("c++", row("C++ guide", &[], None), 115_000),
        ("c++", row("Visual C++", &[], None), 105_000),
        ("1.5", row("15", &[], None), 0),
        ("1.5", row("Version 1.5", &[], None), 105_000),
        ("wifi", row("Wi-Fi", &[], None), 100_000),
        ("wi-fi", row("Wifi", &[], None), 100_000),
        ("dont", row("Don't disturb", &[], None), 90_000),
        ("remnd", row("Reminder", &[], None), 40_000),
        ("remiinder", row("Reminders", &[], None), 40_000),
        ("c++", row("C", &[], None), 100_000),
        ("#", row("C#", &[], None), 60_000),
        ("#", row("C", &[], None), 0),
        ("京", row("東京", &[], None), 60_000),
    ];
    for (query, target, expected) in cases {
        assert_eq!(Query::of(query).score(target), expected, "{query}");
    }
}

#[test]
fn words_ignore_case_accents_and_punctuation() {
    let cases = [
        ("Ärger", "arger"),
        ("Straße", "strasse"),
        ("Q3 - Plan (draft)", "q3 plan draft"),
        ("  New   folder ", "new folder"),
        ("Ἀθήνα Йошкар", "ἀθηνα иошкар"),
        ("Cafe\u{301}", "cafe"),
        (" - ", ""),
    ];
    for (text, spaced) in cases {
        assert_eq!(words(text), spaced, "{text:?}");
    }
}

#[test]
fn a_ranked_list_keeps_its_order_among_equals_and_drops_misses() {
    let names = ["Remote work", "Planning", "Remove", "Report", "Roadmap"];
    let ranked = |query| Query::of(query).rank(names, |name| Target::label(name));
    assert_eq!(ranked("rem"), ["Remote work", "Remove"]);
    assert_eq!(ranked("remove"), ["Remove", "Remote work"]);
    assert_eq!(ranked("work"), ["Remote work"]);
    assert_eq!(ranked(""), names);
}
