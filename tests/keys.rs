//! Host keys read from text (a `ModelRef` id, a route segment) only in their canonical form.

use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey, parse_int_key};

#[test]
fn canonical_integer_strings_parse() {
    assert_eq!(parse_int_key("0"), Some(0));
    assert_eq!(parse_int_key("5"), Some(5));
    assert_eq!(parse_int_key("1234567890"), Some(1_234_567_890));
    assert_eq!(parse_int_key("9223372036854775807"), Some(i64::MAX));
}

#[test]
fn non_canonical_strings_are_refused() {
    for raw in [
        "",
        "05",
        "00",
        "007",
        "+5",
        "-5",
        "-0",
        " 5",
        "5 ",
        "\t5",
        "5\n",
        "5.0",
        "5e1",
        "1_000",
        "0x1f",
        "abc",
        "٥",                                   // an Arabic-Indic digit: not ASCII
        "9223372036854775808",                 // i64::MAX + 1
        "99999999999999999999999999999999999", // far past i64
    ] {
        assert_eq!(parse_int_key(raw), None, "{raw:?} must not parse");
    }
}

#[test]
fn a_ref_key_gives_its_integer_only_when_canonical() {
    assert_eq!(RefKey::Int(7).as_int(), Some(7));
    assert_eq!(RefKey::from("7").as_int(), Some(7));
    assert_eq!(RefKey::from("07").as_int(), None);
    assert_eq!(RefKey::from("acme").as_int(), None);
    assert_eq!(RefKey::from(laravel::str::Uuid::nil()).as_int(), None);
}

#[test]
fn a_model_ref_gives_its_integer_key_only_when_canonical() {
    assert_eq!(ModelRef::new("user", 5).int_key(), Some(5));
    assert_eq!(ModelRef::new("user", "5").int_key(), Some(5));
    assert_eq!(ModelRef::new("user", "05").int_key(), None);
    assert_eq!(ModelRef::new("user", " 5").int_key(), None);
    assert_eq!(ModelRef::new("team", "acme").int_key(), None);
}
