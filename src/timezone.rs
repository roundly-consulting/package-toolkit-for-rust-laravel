//! Time zone names exactly as PHP accepts them.
//!
//! Laravel's `timezone` rule checks a name against `DateTimeZone::listIdentifiers(DateTimeZone::ALL)`,
//! case-sensitively. That list holds the canonical IANA names plus `UTC`, and no
//! backward-compatible links: `US/Eastern`, `Etc/UTC` and `Europe/Kiev` are refused.
//! `laravel::time::tz::TimeZone::get` is wider: it takes every link and ignores case.
//!
//! [`is_valid`] uses PHP's own list, exported from PHP by `tests/fixtures/timezones/generate.php`
//! into the crate (`src/timezones.txt`), so both twins accept the same names:
//!
//! ```
//! use package_toolkit_for_rust_laravel::timezone;
//!
//! assert!(timezone::is_valid("Europe/Bratislava"));
//! assert!(timezone::is_valid("UTC"));
//! assert!(!timezone::is_valid("US/Eastern"));
//! assert!(!timezone::is_valid("europe/bratislava"));
//! ```
//!
//! [`is_valid_with_bc`] is the rule's `all_with_bc` group, PHP's
//! `listIdentifiers(DateTimeZone::ALL_WITH_BC)` (`src/timezones_bc.txt`): the same names plus the
//! backward-compatible links. It reads PHP's list rather than the host's tz database, which may
//! ship without the links (Ubuntu does without `tzdata-legacy`).

use std::collections::HashSet;
use std::sync::LazyLock;

use laravel::time::tz::{self, TimeZone, TimeZoneDatabase};

/// PHP's list, one name per line, after `#` comment lines naming the PHP and timezonedb versions.
const LIST: &str = include_str!("timezones.txt");

/// PHP's `ALL_WITH_BC` list, in the same format.
const LIST_WITH_BC: &str = include_str!("timezones_bc.txt");

static NAMES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| identifiers().collect());

static NAMES_WITH_BC: LazyLock<HashSet<&'static str>> = LazyLock::new(|| identifiers_with_bc().collect());

fn names(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.lines().filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Every name PHP accepts, in PHP's order (`DateTimeZone::listIdentifiers(DateTimeZone::ALL)`).
pub fn identifiers() -> impl Iterator<Item = &'static str> {
    names(LIST)
}

/// Every name of PHP's `DateTimeZone::listIdentifiers(DateTimeZone::ALL_WITH_BC)`, in PHP's order:
/// [`identifiers`] plus the backward-compatible links.
pub fn identifiers_with_bc() -> impl Iterator<Item = &'static str> {
    names(LIST_WITH_BC)
}

/// Whether PHP accepts `name` as a time zone: `UTC` or a name of
/// `DateTimeZone::listIdentifiers(DateTimeZone::ALL)`, spelled exactly. Links (`US/Eastern`),
/// other cases (`europe/london`), padding and offsets (`+01:00`) are refused.
pub fn is_valid(name: &str) -> bool {
    name == "UTC" || NAMES.contains(name)
}

/// Whether `name` is in PHP's `DateTimeZone::listIdentifiers(DateTimeZone::ALL_WITH_BC)`, spelled
/// exactly: [`is_valid`] plus links such as `US/Eastern`, `Europe/Kiev` and `GMT`.
///
/// ```
/// use package_toolkit_for_rust_laravel::timezone;
///
/// assert!(timezone::is_valid_with_bc("US/Eastern"));
/// assert!(timezone::is_valid_with_bc("Europe/Bratislava"));
/// assert!(!timezone::is_valid_with_bc("us/eastern"));
/// ```
pub fn is_valid_with_bc(name: &str) -> bool {
    name == "UTC" || NAMES_WITH_BC.contains(name)
}

/// The zone `name` when PHP accepts it ([`is_valid`]); `None` otherwise.
///
/// ```
/// use package_toolkit_for_rust_laravel::timezone;
///
/// assert!(timezone::get("Europe/Bratislava").is_some());
/// assert!(timezone::get("US/Eastern").is_none());
/// ```
pub fn get(name: &str) -> Option<TimeZone> {
    if !is_valid(name) {
        return None;
    }
    lookup(tz::db(), name)
}

/// The zone `name` when it is in PHP's `ALL_WITH_BC` list ([`is_valid_with_bc`]); `None` otherwise.
///
/// A link such as `US/Eastern` resolves on every host: when the host's tz database lacks it (Ubuntu
/// without `tzdata-legacy`), the copy of the IANA database bundled into the binary answers, so the
/// name never falls back to UTC.
///
/// ```
/// use package_toolkit_for_rust_laravel::timezone;
///
/// let at = laravel::time::Timestamp::from_second(1_783_000_000).unwrap();
/// let eastern = timezone::get_with_bc("US/Eastern").unwrap();
/// let new_york = timezone::get("America/New_York").unwrap();
/// assert_eq!(eastern.to_offset(at), new_york.to_offset(at));
/// assert!(timezone::get_with_bc("us/eastern").is_none());
/// ```
pub fn get_with_bc(name: &str) -> Option<TimeZone> {
    if !is_valid_with_bc(name) {
        return None;
    }
    lookup(tz::db(), name)
}

/// `name` from `primary` (the host's database), else from the bundled IANA database.
fn lookup(primary: &TimeZoneDatabase, name: &str) -> Option<TimeZone> {
    if name == "UTC" {
        return Some(TimeZone::UTC);
    }
    primary
        .get(name)
        .or_else(|_| TimeZoneDatabase::bundled().get(name))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host database without the links (here: none at all) still resolves every listed name
    /// from the bundled copy, to the same rules as the canonical zone.
    #[test]
    fn a_host_without_the_links_still_resolves_them() {
        let empty = TimeZoneDatabase::none();
        let eastern = lookup(&empty, "US/Eastern").expect("bundled US/Eastern");
        let new_york = lookup(&empty, "America/New_York").expect("bundled America/New_York");
        let at = laravel::time::Timestamp::from_second(1_783_000_000).unwrap();
        assert_eq!(eastern.to_offset(at), new_york.to_offset(at));
        for name in identifiers_with_bc() {
            assert!(lookup(&empty, name).is_some(), "{name}");
        }
    }
}
