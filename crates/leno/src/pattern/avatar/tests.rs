use super::initials;

#[test]
fn initials_come_from_the_first_and_last_word() {
    for (name, expected) in [
        ("Ada Lovelace", "AL"),
        ("ada", "A"),
        ("Jean-Luc van der Berg", "JB"),
        ("  (Zoë)  \"élan\" ", "ZÉ"),
        ("李 小龙", "李小"),
        ("— !", ""),
        ("", ""),
    ] {
        assert_eq!(initials(name), expected, "{name}");
    }
}
