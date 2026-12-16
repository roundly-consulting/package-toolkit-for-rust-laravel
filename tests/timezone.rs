//! Q38: time zones are exactly PHP's `DateTimeZone::listIdentifiers(DateTimeZone::ALL)` plus `UTC`,
//! from the list `tests/fixtures/timezones/generate.php` exported from PHP into `src/timezones.txt`.

use laravel::time::tz::TimeZone;
use package_toolkit_for_rust_laravel::timezone;

#[test]
fn php_names_are_accepted() {
    for name in [
        "UTC",
        "Europe/Bratislava",
        "America/New_York",
        "Asia/Kolkata",
        "Europe/Kyiv",
    ] {
        assert!(timezone::is_valid(name), "{name}");
        assert!(timezone::get(name).is_some(), "{name}");
    }
    assert_eq!(timezone::get("UTC"), Some(TimeZone::UTC));
}

#[test]
fn links_cases_padding_and_offsets_are_refused() {
    for name in [
        "US/Eastern",
        "Etc/UTC",
        "Etc/GMT+1",
        "Europe/Kiev",
        "GMT",
        "utc",
        "europe/bratislava",
        "EUROPE/BRATISLAVA",
        " Europe/Bratislava",
        "Europe/Bratislava ",
        "+01:00",
        "CET",
        "",
    ] {
        assert!(!timezone::is_valid(name), "{name:?}");
        assert!(timezone::get(name).is_none(), "{name:?}");
    }
    // The deviation this replaces: Laravel Rust's lookup can take links and ignores case. Not
    // asserted: whether it finds `US/Eastern` depends on the host's tz database (Ubuntu runners
    // ship without the backward links).
    assert!(TimeZone::get("europe/bratislava").is_ok());
}

#[test]
fn the_list_is_phps_and_every_name_resolves() {
    let list = include_str!("../src/timezones.txt");
    let header = list.lines().nth(1).unwrap();
    let count: usize = header
        .split(", ")
        .find_map(|part| part.strip_suffix(" identifiers."))
        .unwrap()
        .parse()
        .unwrap();

    let names: Vec<&str> = timezone::identifiers().collect();
    assert_eq!(names.len(), count, "the header's count");
    assert!(names.len() > 400);
    assert_eq!(names.last(), Some(&"UTC"));
    let unique: std::collections::HashSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "no duplicates");
    for name in &names {
        assert!(timezone::is_valid(name), "{name}");
        // Laravel Rust's bundled tz database knows every zone PHP lists.
        assert!(timezone::get(name).is_some(), "{name} doesn't resolve");
    }
}

#[test]
fn the_bc_list_adds_phps_links() {
    for link in ["US/Eastern", "Europe/Kiev", "Etc/UTC", "GMT", "Etc/GMT+2"] {
        assert!(timezone::is_valid_with_bc(link), "{link}");
        assert!(!timezone::is_valid(link), "{link}");
    }
    for name in timezone::identifiers() {
        assert!(timezone::is_valid_with_bc(name), "{name}");
    }
    for name in ["us/eastern", " US/Eastern", "+01:00", ""] {
        assert!(!timezone::is_valid_with_bc(name), "{name:?}");
    }
    let header = include_str!("../src/timezones_bc.txt").lines().nth(1).unwrap();
    let count = timezone::identifiers_with_bc().count();
    assert!(header.ends_with(&format!(", {count} identifiers.")), "{header}");
}
