//! ULIDs spelled the way PHP stores them: lower case.
//!
//! PHP's `HasUlids` stores a new key as `strtolower((string) Str::ulid())`. Laravel Rust binds,
//! prints and serializes its [`Ulid`] upper case. PostgreSQL and SQLite compare text
//! case-sensitively (MySQL too, under a binary collation), so a bound `Ulid` misses every row PHP
//! wrote: `eq`, `is_in` and joins find nothing.
//!
//! [`LowerUlid`] is a ULID that binds, prints and serializes **lower case** and reads either case.
//! Use it wherever a crate stores or compares a ULID, as the key type of its `ulid-keys` /
//! `ulid-ids` builds:
//!
//! ```ignore
//! #[cfg(feature = "ulid-keys")]
//! pub type OwnerId = package_toolkit_for_rust_laravel::ulid::LowerUlid;
//! ```
//!
//! A model keyed by `LowerUlid` gets a fresh key on `create` like a `Ulid`-keyed one. For raw SQL,
//! bind [`to_lower`] of a `Ulid`, or the `LowerUlid` itself.
//!
//! **Keyset paging.** Lower-case ULIDs sort by time under every collation, so `where id > last`
//! walks them in order. A table that mixes cases (rows an older build wrote upper case) doesn't:
//! under byte order every lower-case key sorts after every upper-case one. Keep the guard against
//! a cursor that doesn't advance in every keyset loop.

use std::fmt;
use std::str::FromStr;

use laravel::str::Ulid;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A ULID that binds, prints and serializes lower case (PHP's `HasUlids` spelling) and reads
/// either case.
///
/// It orders like the [`Ulid`] it wraps: by time, then randomness. `Display` and JSON give the
/// 26 lower-case characters, such as `01arz3ndektsv4rrffq69g5fav`.
///
/// ```
/// use package_toolkit_for_rust_laravel::ulid::LowerUlid;
///
/// let id: LowerUlid = "01ARZ3NDEKTSV4RRFFQ69G5FAV".parse()?;
/// assert_eq!(id.to_string(), "01arz3ndektsv4rrffq69g5fav");
/// assert_eq!(id, "01arz3ndektsv4rrffq69g5fav".parse()?);
/// # Ok::<(), package_toolkit_for_rust_laravel::ulid::InvalidUlid>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LowerUlid(Ulid);

impl LowerUlid {
    /// A new ULID for now, as `laravel::str::ulid()` makes one.
    #[must_use]
    pub fn generate() -> Self {
        Self(laravel::str::ulid())
    }

    /// The wrapped [`Ulid`].
    #[must_use]
    pub const fn ulid(self) -> Ulid {
        self.0
    }
}

impl From<Ulid> for LowerUlid {
    fn from(id: Ulid) -> Self {
        Self(id)
    }
}

impl From<LowerUlid> for Ulid {
    fn from(id: LowerUlid) -> Self {
        id.0
    }
}

impl fmt::Display for LowerUlid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&to_lower(self.0))
    }
}

/// Text that isn't one ULID: not 26 Crockford base32 characters, mixed case, or past the largest
/// ULID (`7ZZZZZZZZZZZZZZZZZZZZZZZZZ`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("[{text}] is not a ULID in one case.")]
pub struct InvalidUlid {
    text: String,
}

impl InvalidUlid {
    /// The text that was refused.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Reads a ULID written all upper case (Laravel Rust, `Str::ulid()`) or all lower case
/// (`HasUlids`). Mixed case is refused, so one key has two spellings at most.
impl FromStr for LowerUlid {
    type Err = InvalidUlid;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidUlid { text: text.to_owned() };
        let one_case =
            text.bytes().all(|byte| !byte.is_ascii_lowercase()) || text.bytes().all(|byte| !byte.is_ascii_uppercase());
        // 26 characters hold 130 bits: a first character past `7` would overflow 128, and the
        // decoder drops the extra bits, so `8ZZ…` would alias `0ZZ…`. PHP's `Str::isUlid` refuses it too.
        if text.len() != 26 || !one_case || !matches!(text.as_bytes()[0], b'0'..=b'7') {
            return Err(invalid());
        }
        text.parse::<Ulid>().map(Self).map_err(|_| invalid())
    }
}

impl Serialize for LowerUlid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for LowerUlid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = std::borrow::Cow::<'de, str>::deserialize(deserializer)?;
        text.parse().map_err(D::Error::custom)
    }
}

/// `id` as lower-case text, the spelling PHP's `HasUlids` stores, for a raw-SQL bind or a text
/// column.
///
/// ```
/// let id: laravel::str::Ulid = "01ARZ3NDEKTSV4RRFFQ69G5FAV".parse()?;
/// assert_eq!(package_toolkit_for_rust_laravel::ulid::to_lower(id), "01arz3ndektsv4rrffq69g5fav");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn to_lower(id: Ulid) -> String {
    let mut text = id.to_string();
    text.make_ascii_lowercase();
    text
}

/// `text` as a lower-case ULID when it spells one in one case, such as a key read from a
/// `ModelRef` or a route: `None` otherwise.
///
/// ```
/// use package_toolkit_for_rust_laravel::ulid::canonical;
///
/// assert_eq!(canonical("01ARZ3NDEKTSV4RRFFQ69G5FAV").as_deref(), Some("01arz3ndektsv4rrffq69g5fav"));
/// assert_eq!(canonical("01Arz3NDEKTSV4RRFFQ69G5FAV"), None);
/// assert_eq!(canonical("5"), None);
/// ```
#[must_use]
pub fn canonical(text: &str) -> Option<String> {
    text.parse::<LowerUlid>().ok().map(|id| id.to_string())
}

#[cfg(feature = "database")]
mod database {
    use std::borrow::Cow;

    use laravel::db::{AnyRow, Decode, Nullable, Value};
    use laravel::model::{KeySource, ModelKey, Ordered};

    use super::LowerUlid;

    impl Nullable for LowerUlid {
        fn null() -> Value<'static> {
            Value::Text(None)
        }
    }

    impl From<LowerUlid> for Value<'_> {
        fn from(id: LowerUlid) -> Self {
            Self::Text(Some(Cow::Owned(id.to_string())))
        }
    }

    impl From<&LowerUlid> for Value<'_> {
        fn from(id: &LowerUlid) -> Self {
            (*id).into()
        }
    }

    impl From<&&LowerUlid> for Value<'_> {
        fn from(id: &&LowerUlid) -> Self {
            (**id).into()
        }
    }

    /// Reads the column in either case, so rows an upper-case build wrote still load.
    impl Decode for LowerUlid {
        fn decode(row: &AnyRow, index: usize) -> laravel::Result<Self> {
            let text = String::decode(row, index)?;
            text.parse().map_err(|error| laravel::Error::new(500, error))
        }
    }

    /// A `LowerUlid` key is generated on `create`, like a `Ulid` key.
    impl ModelKey for LowerUlid {
        fn source() -> KeySource<Self> {
            KeySource::Generated(Self::generate())
        }
    }

    impl Ordered for LowerUlid {
        type Value = Self;
    }

    /// A route parameter in its stored spelling, so `route(show, &model)` links to the row.
    impl laravel::url::RouteParam for LowerUlid {
        fn to_route_param(&self) -> String {
            self.to_string()
        }
    }
}
