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

use std::collections::HashSet;
use std::sync::LazyLock;

use laravel::time::tz::TimeZone;

/// PHP's list, one name per line, after `#` comment lines naming the PHP and timezonedb versions.
const LIST: &str = include_str!("timezones.txt");

static NAMES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| identifiers().collect());

/// Every name PHP accepts, in PHP's order (`DateTimeZone::listIdentifiers(DateTimeZone::ALL)`).
pub fn identifiers() -> impl Iterator<Item = &'static str> {
    LIST.lines().filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Whether PHP accepts `name` as a time zone: `UTC` or a name of
/// `DateTimeZone::listIdentifiers(DateTimeZone::ALL)`, spelled exactly. Links (`US/Eastern`),
/// other cases (`europe/london`), padding and offsets (`+01:00`) are refused.
pub fn is_valid(name: &str) -> bool {
    name == "UTC" || NAMES.contains(name)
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
    if name == "UTC" {
        return Some(TimeZone::UTC);
    }
    if !is_valid(name) {
        return None;
    }
    TimeZone::get(name).ok()
}
