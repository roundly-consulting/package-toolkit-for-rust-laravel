//! ULIDs spelled the way PHP stores them: lower case.
//!
//! PHP's `HasUlids` stores a new key as `strtolower((string) Str::ulid())`. Since Laravel Rust
//! 0.4, [`laravel::str::Ulid`] does the same: it displays, serializes, binds and stores lower case
//! and parses either case. Use it wherever a crate stores or compares a ULID, as the key type of
//! its `ulid-keys` / `ulid-ids` builds:
//!
//! ```ignore
//! #[cfg(feature = "ulid-keys")]
//! pub type OwnerId = laravel::str::Ulid;
//! ```
//!
//! This module adds what the framework type leaves out:
//!
//! - [`nil`], the all-zero ULID, for a placeholder or a key that matches no row (`Ulid` has no
//!   `Default`);
//! - [`parse_one_case`], a parser that refuses mixed case, for a crate that keeps one key to two
//!   spellings at most.
//!
//! **Keyset paging.** Lower-case ULIDs sort by time under every collation, so `where id > last`
//! walks them in order. A table that mixes cases (rows an upper-case build wrote) doesn't: under
//! byte order every lower-case key sorts after every upper-case one. Lower-case such rows once
//! (`UPDATE t SET id = lower(id)`, and the columns that reference them), and keep the guard
//! against a cursor that doesn't advance in every keyset loop.

pub use laravel::str::Ulid;

/// The all-zero ULID, `00000000000000000000000000`: a placeholder for a row that isn't saved yet,
/// or a key that matches no row. No [`Ulid`] a clock makes is equal to it.
///
/// ```
/// use package_toolkit_for_rust_laravel::ulid;
///
/// assert_eq!(ulid::nil().to_string(), "00000000000000000000000000");
/// assert_ne!(ulid::nil(), laravel::str::ulid());
/// ```
#[must_use]
pub fn nil() -> Ulid {
    Ulid::from(::ulid::Ulid::nil())
}

/// `text` as a ULID when it spells one all upper case (Laravel Rust before 0.4, `Str::ulid()`) or
/// all lower case (`HasUlids`): `None` for mixed case and for anything that isn't a ULID.
///
/// `text.parse::<Ulid>()` reads mixed case too. Use this where a crate keeps one key to two
/// spellings at most, as the toolkit's `LowerUlid` did before 0.2.
///
/// ```
/// use package_toolkit_for_rust_laravel::ulid::parse_one_case;
///
/// let id = parse_one_case("01ARZ3NDEKTSV4RRFFQ69G5FAV").map(|id| id.to_string());
/// assert_eq!(id.as_deref(), Some("01arz3ndektsv4rrffq69g5fav"));
/// assert_eq!(parse_one_case("01Arz3NDEKTSV4RRFFQ69G5FAV"), None);
/// assert_eq!(parse_one_case("5"), None);
/// ```
#[must_use]
pub fn parse_one_case(text: &str) -> Option<Ulid> {
    let one_case =
        text.bytes().all(|byte| !byte.is_ascii_lowercase()) || text.bytes().all(|byte| !byte.is_ascii_uppercase());
    one_case.then(|| text.parse().ok()).flatten()
}
