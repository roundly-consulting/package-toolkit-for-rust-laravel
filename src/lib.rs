//! # Package Toolkit for Rust Laravel
//!
//! Building blocks that every Roundly Laravel Rust package shares:
//!
//! - [`translation`]: translations for packages and applications, read from embedded JSON
//!   files (`resources/lang/<locale>/<group>.json`), with `:placeholder` replacement and
//!   Laravel's plural syntax. Laravel Rust has no localization yet, so this fills the gap.
//! - [`locale`]: the current locale of a request, job or command, a fallback locale, and a
//!   middleware that picks the locale from `Accept-Language`.
//! - [`config`]: configuration values that fail loudly, such as [`config::Secret`] (never
//!   printed) and [`config::Ranged`] (an integer with bounds), plus [`config::ConfigError`] for
//!   checks a provider runs at boot.
//! - [`retry_after`]: the [`retry_after::RetryAfter`] contract for errors that tell a caller
//!   when to try again.
//! - [`reference`](mod@reference): [`reference::ModelRef`] (`{type, id}` of any host model), the swappable
//!   [`reference::RenderReference`] contract that renders references in responses, and
//!   [`reference::parse_int_key`], which reads an integer key only in its canonical form.
//! - [`app`]: [`app::resolve`] and [`app::ensure_running`], which return an error instead of
//!   panicking outside a running application.
//! - [`ulid`]: [`ulid::LowerUlid`], a ULID that binds and prints lower case, the spelling PHP's
//!   `HasUlids` stores, so a crate's queries find the rows PHP wrote.
//! - [`timezone`]: [`timezone::is_valid`], the zone names PHP accepts
//!   (`DateTimeZone::listIdentifiers(DateTimeZone::ALL)`), from a list exported from PHP.
//! - `database` (feature `database`): a query builder for any model type, for code generic
//!   over host models, the connection a model was read from, and `SoftDeletable`, the hook that
//!   hides a trashed host model where PHP's `SoftDeletes` scope would.
//! - `lock` (feature `database`): `lock::transaction`, a transaction holding an advisory lock on
//!   a `(type, id)` pair, for a host model the crate can't lock by row.
//!
//! A crate whose public API takes a [`reference::ModelRef`], or has a contract a host
//! implements, re-exports what the host needs, so the host doesn't add the toolkit just for that:
//!
//! ```ignore
//! pub use package_toolkit_for_rust_laravel::async_trait;
//! pub use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
//! ```
//!
//! A package's service provider calls [`configure`] from its own `config` method, so the
//! toolkit's configuration sections are loaded with the package's:
//!
//! ```ignore
//! use laravel::config::{Config, Env};
//! use laravel::container::Registrar;
//! use laravel::foundation::ServiceProvider;
//!
//! static LANG: laravel::embed::Embedded = laravel::embed!("resources/lang");
//!
//! pub struct CommentsServiceProvider;
//!
//! impl ServiceProvider for CommentsServiceProvider {
//!     fn config(&self, config: &mut Config, env: &Env) {
//!         package_toolkit_for_rust_laravel::configure(config, env);
//!         config.discover(env!("CARGO_CRATE_NAME"), env);
//!     }
//!
//!     fn register(&self, _app: &mut Registrar) {
//!         package_toolkit_for_rust_laravel::translation::register("comments", &LANG);
//!     }
//! }
//! ```

pub mod app;
pub mod config;
#[cfg(feature = "database")]
pub mod database;
pub mod locale;
#[cfg(feature = "database")]
pub mod lock;
pub mod reference;
pub mod retry_after;
pub mod timezone;
pub mod translation;
pub mod ulid;

/// `#[async_trait]`, for async methods on contracts resolved as trait objects
/// (`Inject<dyn Contract>`). Packages use this re-export rather than depending on `async-trait`.
pub use async_trait::async_trait;

/// The name the toolkit's configuration sections are discovered under.
const CRATE_NAME: &str = env!("CARGO_CRATE_NAME");

/// Loads the toolkit's configuration sections ([`locale::LocaleConfig`]) from the environment.
///
/// Call it from your package provider's `config` method. Calling it from several providers is
/// harmless: each call reads the same environment into the same section.
pub fn configure(config: &mut laravel::config::Config, env: &laravel::config::Env) {
    config.discover(CRATE_NAME, env);
}
