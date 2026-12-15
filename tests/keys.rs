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

#[test]
fn cr1_u64_and_usize_keys_convert() {
    assert_eq!(RefKey::from(7u64), RefKey::Int(7));
    assert_eq!(RefKey::from(7usize), RefKey::Int(7));
    assert_eq!(
        RefKey::from(u64::try_from(i64::MAX).unwrap_or_default()),
        RefKey::Int(i64::MAX)
    );
    assert_eq!(
        RefKey::from(u64::MAX),
        RefKey::String("18446744073709551615".to_owned())
    );
    assert_eq!(ModelRef::new("post", 5u64), ModelRef::new("post", 5));
}

fn hash_of(key: &RefKey) -> u64 {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(key)
}

#[test]
fn cr2_a_canonical_string_key_equals_the_integer_key() {
    assert_eq!(RefKey::from("5"), RefKey::Int(5));
    assert_eq!(RefKey::Int(5), RefKey::from("5"));
    assert_eq!(hash_of(&RefKey::from("5")), hash_of(&RefKey::Int(5)));
    assert_eq!(ModelRef::new("post", "5"), ModelRef::new("post", 5));
    let read_back: ModelRef = serde_json::from_value(serde_json::json!({"type": "post", "id": "5"})).unwrap();
    assert_eq!(read_back, ModelRef::new("post", 5));

    for spelling in ["05", " 5", "+5", "5 ", "-5"] {
        assert_ne!(RefKey::from(spelling), RefKey::Int(5), "{spelling:?}");
    }
    assert_ne!(RefKey::from("-5"), RefKey::Int(-5));

    let set: std::collections::HashSet<ModelRef> = [
        ModelRef::new("post", 5),
        ModelRef::new("post", "5"),
        ModelRef::new("post", "05"),
        ModelRef::new("user", 5),
    ]
    .into_iter()
    .collect();
    assert_eq!(set.len(), 3);

    assert_eq!(RefKey::from("5").cmp(&RefKey::Int(5)), std::cmp::Ordering::Equal);
    assert!(RefKey::Int(5) < RefKey::from("6"));
    assert!(RefKey::from("10") > RefKey::Int(9));
    assert!(RefKey::Int(i64::MAX) < RefKey::from("acme"));
    assert!(RefKey::from("05") > RefKey::Int(i64::MAX));

    // The wire form is unchanged.
    assert_eq!(serde_json::to_value(RefKey::from("5")).unwrap(), serde_json::json!("5"));
    assert_eq!(serde_json::to_value(RefKey::Int(5)).unwrap(), serde_json::json!(5));
}
