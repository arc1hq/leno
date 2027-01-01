use super::{File, Fit, Reason, Rules, extensions, format_size, media_type};

fn file<'a>(name: &'a str, media_type: &'a str) -> File<'a> {
    File {
        name,
        size: Some(10),
        media_type,
    }
}

fn sized(name: &str, size: u64) -> File<'_> {
    File {
        name,
        size: Some(size),
        media_type: "",
    }
}

fn takes(accept: &str, file: File<'_>) -> bool {
    Rules::new().accept(accept).check(&[file], 0) == [Ok(())]
}

#[test]
fn accepted_types_are_trimmed_lowercased_and_never_empty() {
    let rules = Rules::new().accept(" image/*, .PDF ,,");
    assert_eq!(rules.accepted_types(), ["image/*", ".pdf"]);
    assert_eq!(Rules::new().accept("").accepted_types(), [""; 0]);
}

#[test]
fn media_types_groups_and_extensions_match() {
    let accept = "image/*,application/pdf,.csv";
    assert!(takes(accept, file("a.png", "image/png")));
    assert!(takes(accept, file("a.pdf", "application/pdf")));
    assert!(!takes(accept, file("a.txt", "text/plain")));
    assert!(takes("*/*", file("a.txt", "text/plain")));
    assert!(takes("*", file("a", "")));
    assert!(takes("", file("a.txt", "text/plain")));
    assert!(!takes("image*", file("a.png", "image/png")), "not a group");
}

#[test]
fn an_extension_matches_the_name_whatever_type_is_reported() {
    assert!(takes(".csv", file("data.CSV", "application/vnd.ms-excel")));
    assert!(takes(".sketch", file("logo.sketch", "")));
    assert!(!takes("image/*", file("logo.sketch", "")));
}

#[test]
fn a_known_extension_stands_in_for_a_missing_type() {
    assert!(takes("image/*", file("photo.HEIC", "")));
    assert!(!takes("image/*", file("notes.pdf", "")));
    assert!(
        !takes("image/*", file("photo.png", "text/plain")),
        "a reported type wins"
    );
}

#[test]
fn type_parameters_and_case_are_ignored() {
    assert!(takes("text/csv", file("a.csv", "Text/CSV; charset=utf-8")));
}

#[test]
fn each_refused_file_has_its_first_reason() {
    let rules = Rules::new()
        .accept("image/*")
        .multiple()
        .max_size(100)
        .min_size(2);
    let files = [
        sized("a.png", 5),
        sized("b.txt", 500),
        sized("c.png", 1),
        sized("d.png", 101),
        sized("e.png", 100),
    ];
    assert_eq!(
        rules.check(&files, 0),
        [
            Ok(()),
            Err(Reason::Type),
            Err(Reason::TooSmall),
            Err(Reason::TooLarge),
            Ok(()),
        ]
    );
}

#[test]
fn folders_and_files_that_are_gone_are_refused() {
    let folder = File {
        name: "photos.png",
        size: None,
        media_type: "",
    };
    let rules = Rules::new().accept("image/*");
    assert_eq!(rules.check(&[folder], 0), [Err(Reason::Unreadable)]);
}

#[test]
fn the_first_files_take_the_room_and_refused_ones_use_none() {
    let rules = Rules::new().accept("image/*").multiple().max_files(2);
    let files = ["a.txt", "b.png", "c.png", "d.png"].map(|name| file(name, ""));
    assert_eq!(
        rules.check(&files, 0),
        [Err(Reason::Type), Ok(()), Ok(()), Err(Reason::TooMany)]
    );
}

#[test]
fn files_already_held_count_only_when_new_ones_join_them() {
    let many = Rules::new().multiple().max_files(3);
    assert_eq!(many.room(2), 1);
    assert_eq!(many.room(5), 0);
    assert_eq!(Rules::new().multiple().room(9), usize::MAX - 9);

    let one = Rules::new();
    assert_eq!(one.room(1), 1, "a new file replaces the one held");
    assert_eq!(
        one.check(&[file("a", ""), file("b", "")], 1),
        [Ok(()), Err(Reason::TooMany)]
    );
}

#[test]
fn a_limit_of_none_refuses_every_file() {
    for rules in [
        Rules::new().max_files(0),
        Rules::new().multiple().max_files(0),
    ] {
        assert_eq!(rules.check(&[file("a", "")], 0), [Err(Reason::TooMany)]);
        assert_eq!(rules.fit(&[file("a", "")], 0), Fit::None(Reason::TooMany));
    }
}

#[test]
fn a_drag_tells_whether_all_some_or_none_fit() {
    let rules = Rules::new().accept("image/*").multiple().max_files(2);
    let [a, b, c, text] = ["a.png", "b.png", "c.png", "d.txt"].map(|name| file(name, ""));
    assert_eq!(rules.fit(&[a, b], 0), Fit::All);
    assert_eq!(rules.fit(&[a, text], 0), Fit::Some);
    assert_eq!(rules.fit(&[a, b, c], 0), Fit::Some);
    assert_eq!(rules.fit(&[text], 0), Fit::None(Reason::Type));
    assert_eq!(rules.fit(&[a], 2), Fit::None(Reason::TooMany));
    assert_eq!(rules.fit(&[], 2), Fit::All, "nothing is known to be wrong");
}

#[test]
fn reasons_name_the_limit() {
    let rules = Rules::new()
        .multiple()
        .max_files(3)
        .max_size(5_000_000)
        .min_size(1000);
    assert_eq!(rules.explain(Reason::TooLarge), "Larger than 5 MB");
    assert_eq!(rules.explain(Reason::TooSmall), "Smaller than 1 kB");
    assert_eq!(rules.explain(Reason::TooMany), "Only 3 files can be added");
    assert_eq!(
        Rules::new().explain(Reason::TooMany),
        "Only one file can be added"
    );
}

#[test]
fn types_and_extensions_translate_both_ways() {
    assert_eq!(media_type("Report.PDF"), Some("application/pdf"));
    assert_eq!(media_type("Makefile"), None);
    assert_eq!(extensions(".sketch"), [".sketch"]);
    assert_eq!(extensions("image/jpeg"), [".jpeg", ".jpg"]);
    assert!(extensions("video/*").contains(&".mp4"));
    assert_eq!(extensions("*/*"), [""; 0]);
    assert_eq!(extensions("font/otf"), [""; 0]);
}

#[test]
fn sizes_read_in_the_largest_unit_that_fits() {
    for (bytes, text) in [
        (0, "0 bytes"),
        (1, "1 byte"),
        (512, "512 bytes"),
        (1000, "1 kB"),
        (1536, "1.5 kB"),
        (9_960, "10 kB"),
        (999_400, "999 kB"),
        (999_999, "1 MB"),
        (25_000_000, "25 MB"),
        (999_600_000, "1 GB"),
        (4_200_000_000_000_000, "4200 TB"),
    ] {
        assert_eq!(format_size(bytes), text);
    }
}
