//! Configuration values that fail loudly.
//!
//! Laravel Rust reads a configuration section from the environment and refuses to start when a
//! variable doesn't parse into its field's type. These types put the package's rules into the
//! field's type, so a bad value stops the application at boot instead of misbehaving later:
//!
//! ```
//! use laravel::config::Section;
//! use package_toolkit_for_rust_laravel::config::{Ranged, Secret};
//!
//! #[derive(Clone, Section)]
//! pub struct CommentsConfig {
//!     /// Comments per page, 1 to 100.
//!     #[env("COMMENTS_PER_PAGE", default = "20")]
//!     pub per_page: Ranged<1, 100>,
//!
//!     /// The spam filter's API key. Never printed.
//!     #[env("COMMENTS_AKISMET_KEY")]
//!     pub akismet_key: Option<Secret>,
//! }
//! ```
//!
//! For rules that span several values, return a [`ConfigError`] from the provider's `boot`
//! method. Its messages name the variable and the expected value, and never a secret's value.

use std::fmt;
use std::str::FromStr;

use subtle::{Choice, ConstantTimeEq};

/// A secret string, such as an API key, that never appears in `Debug` or `Display` output.
///
/// Read it with [`Secret::expose`]. A secret doesn't implement `Serialize`, so it can't end up
/// in a JSON response by accident.
///
/// `==` compares two secrets in constant time ([`ConstantTimeEq`]), so comparing a submitted
/// token with a configured one doesn't leak how many leading bytes matched. Only the length can
/// show.
#[derive(Clone, Default)]
pub struct Secret(String);

impl Secret {
    /// Wraps a value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The secret value.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Whether the secret is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl ConstantTimeEq for Secret {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.0.as_bytes().ct_eq(other.0.as_bytes())
    }
}

impl PartialEq for Secret {
    fn eq(&self, other: &Self) -> bool {
        self.ct_eq(other).into()
    }
}

impl Eq for Secret {}

impl FromStr for Secret {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(Self(value.to_owned()))
    }
}

impl From<&str> for Secret {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for Secret {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret([redacted])")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[redacted]")
    }
}

/// An integer from `MIN` to `MAX`, inclusive. Anything else fails to parse, so an out-of-range
/// variable stops the application at boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ranged<const MIN: i64, const MAX: i64>(i64);

impl<const MIN: i64, const MAX: i64> Ranged<MIN, MAX> {
    /// The value, or an error when it's outside `MIN..=MAX`.
    pub fn new(value: i64) -> Result<Self, ConfigValueError> {
        if (MIN..=MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ConfigValueError(format!(
                "expected an integer from {MIN} to {MAX}, got {value}"
            )))
        }
    }

    /// The value.
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl<const MIN: i64, const MAX: i64> Default for Ranged<MIN, MAX> {
    /// `MIN`.
    fn default() -> Self {
        Self(MIN)
    }
}

impl<const MIN: i64, const MAX: i64> FromStr for Ranged<MIN, MAX> {
    type Err = ConfigValueError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let parsed = value
            .trim()
            .parse::<i64>()
            .map_err(|_| ConfigValueError(format!("expected an integer from {MIN} to {MAX}")))?;
        Self::new(parsed)
    }
}

impl<const MIN: i64, const MAX: i64> fmt::Display for Ranged<MIN, MAX> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl<const MIN: i64, const MAX: i64> From<&str> for Ranged<MIN, MAX> {
    /// A default written in code, as in `#[env("PER_PAGE", default = "20")]`.
    ///
    /// # Panics
    ///
    /// Panics when the text isn't an integer in `MIN..=MAX`: a bad default is a bug in the
    /// package, and it shows on the first boot.
    fn from(value: &str) -> Self {
        match value.parse() {
            Ok(ranged) => ranged,
            Err(error) => panic!("the default `{value}` is invalid: {error}"),
        }
    }
}

impl<const MIN: i64, const MAX: i64> From<i64> for Ranged<MIN, MAX> {
    /// A value written in code.
    ///
    /// # Panics
    ///
    /// Panics when the value is outside `MIN..=MAX`: a default out of its own range is a bug in
    /// the package, and it shows on the first boot.
    fn from(value: i64) -> Self {
        assert!(
            (MIN..=MAX).contains(&value),
            "the default {value} is outside {MIN}..={MAX}"
        );
        Self(value)
    }
}

impl<const MIN: i64, const MAX: i64> From<Ranged<MIN, MAX>> for i64 {
    fn from(value: Ranged<MIN, MAX>) -> Self {
        value.0
    }
}

/// Why a configuration value didn't parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ConfigValueError(pub String);

/// A configuration problem a package finds in its provider's `boot` method.
///
/// Every message names the variable, so the operator knows what to fix. The secret variants
/// describe the value's shape, never the value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// A required variable is not set.
    #[error("`{key}` is required, but isn't set.")]
    Missing {
        /// The variable.
        key: String,
    },

    /// A variable holds a value the package can't use.
    #[error("`{key}` is set to `{value}`, but {expected}.")]
    Invalid {
        /// The variable.
        key: String,
        /// The value it holds.
        value: String,
        /// What the package expected, as in `"expected one of: a, b"`.
        expected: String,
    },

    /// A secret variable holds a value the package can't use. The value is never shown.
    #[error("`{key}` holds a secret that {problem}.")]
    InvalidSecret {
        /// The variable.
        key: String,
        /// What's wrong with it, as in `"is shorter than 32 bytes"`.
        problem: String,
    },

    /// Two or more variables conflict.
    #[error("{message}")]
    Conflict {
        /// What conflicts, naming each variable.
        message: String,
    },
}

impl ConfigError {
    /// A required variable isn't set.
    pub fn missing(key: impl Into<String>) -> Self {
        Self::Missing { key: key.into() }
    }

    /// A variable holds a value the package can't use.
    pub fn invalid(key: impl Into<String>, value: impl fmt::Display, expected: impl Into<String>) -> Self {
        Self::Invalid {
            key: key.into(),
            value: value.to_string(),
            expected: expected.into(),
        }
    }

    /// A variable isn't one of the allowed values.
    pub fn not_one_of(key: impl Into<String>, value: impl fmt::Display, allowed: &[&str]) -> Self {
        Self::invalid(key, value, format!("expected one of: {}", allowed.join(", ")))
    }

    /// A secret variable is unusable. Describe the problem, never the value.
    pub fn invalid_secret(key: impl Into<String>, problem: impl Into<String>) -> Self {
        Self::InvalidSecret {
            key: key.into(),
            problem: problem.into(),
        }
    }

    /// Variables that conflict with each other.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict {
            message: message.into(),
        }
    }
}

/// Checks that `value` is one of `allowed`, for a string a provider validates at boot.
pub fn ensure_one_of(key: &str, value: &str, allowed: &[&str]) -> Result<(), ConfigError> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(ConfigError::not_one_of(key, value, allowed))
    }
}

/// Checks that a required string is set and not blank.
pub fn ensure_present(key: &str, value: Option<&str>) -> Result<(), ConfigError> {
    match value {
        Some(value) if !value.trim().is_empty() => Ok(()),
        _ => Err(ConfigError::missing(key)),
    }
}
