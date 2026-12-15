//! The current locale.
//!
//! The locale lives in the context of the request, queued job or console command that sets it,
//! so the locale one request sets never reaches another request. Without a locale of its own, a
//! context uses `APP_LOCALE` (default `en`). Translations that miss in the current locale fall
//! back to `APP_FALLBACK_LOCALE` (default `en`).
//!
//! ```no_run
//! use package_toolkit_for_rust_laravel::locale;
//!
//! locale::set("sk");
//! assert_eq!(locale::current(), "sk");
//! ```
//!
//! # Where the locale travels
//!
//! The locale is a hidden context value, and Laravel Rust carries the context further by
//! design:
//!
//! - **Spawned tasks share it.** A task started with `laravel::task::spawn` shares its parent's
//!   context, so [`set`] in the task changes the locale of the whole request. For a temporary
//!   locale, use [`using`], which never touches the shared context.
//! - **Queued jobs inherit it.** A job (or a queued mail or notification) dispatched while the
//!   locale is `sk` runs in `sk`, because Laravel Rust copies hidden context values into the
//!   job's payload. Plain Laravel doesn't do that: there, a job runs in `app.locale` unless it
//!   sets one. Code that renders for someone else, such as a notification to a user who reads
//!   English, sets the recipient's locale itself, with [`using`] or [`set`] inside the job.
//!
//! To pick the locale from the `Accept-Language` header, add [`set_locale_from_request`] to
//! your application's `web` or `api` middleware. It only picks a locale listed in
//! `APP_SUPPORTED_LOCALES` (default: `APP_LOCALE` and `APP_FALLBACK_LOCALE`).
//!
//! The settings come from [`LocaleConfig`], which a package provider loads by calling
//! [`crate::configure`]. When no provider loaded it, the toolkit reads `APP_LOCALE`,
//! `APP_FALLBACK_LOCALE` and `APP_SUPPORTED_LOCALES` from the process environment.

use std::cell::RefCell;

use laravel::config::{Env, Section};
use laravel::context::{self, Context};
use laravel::http::{Next, Request, Response, middleware};

/// The context key the current locale is kept under. Hidden, so it stays out of log lines.
const CONTEXT_KEY: &str = "roundly.locale";

/// The locale used when nothing else is configured.
pub const DEFAULT_LOCALE: &str = "en";

/// The longest locale name [`is_valid`] accepts.
const MAX_LENGTH: usize = 35;

thread_local! {
    /// The locales [`using`] set, innermost last. `using` runs a synchronous callback, which
    /// can't yield to another task, so a thread-local is exactly as wide as the callback, and
    /// sibling tasks sharing the context never see it.
    static OVERRIDES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Locale settings, read from the environment.
#[derive(Debug, Clone, Section)]
pub struct LocaleConfig {
    /// The locale a context starts with.
    #[env("APP_LOCALE", default = "en")]
    pub locale: String,

    /// The locale a missing translation falls back to.
    #[env("APP_FALLBACK_LOCALE", default = "en")]
    pub fallback_locale: String,

    /// The locales [`set_locale_from_request`] may choose, such as `en,sk`. Empty means
    /// `locale` and `fallback_locale`.
    #[env("APP_SUPPORTED_LOCALES", separator = ",")]
    pub supported_locales: Vec<String>,
}

impl LocaleConfig {
    /// The locales a request may choose: `supported_locales`, or the locale and the fallback
    /// locale when that list is empty.
    pub fn supported(&self) -> Vec<String> {
        let mut locales: Vec<String> = if self.supported_locales.is_empty() {
            vec![self.locale.clone(), self.fallback_locale.clone()]
        } else {
            self.supported_locales
                .iter()
                .map(|locale| locale.trim().to_owned())
                .collect()
        };
        let mut seen = Vec::with_capacity(locales.len());
        locales.retain(|locale| {
            !locale.is_empty() && !seen.contains(locale) && {
                seen.push(locale.clone());
                true
            }
        });
        locales
    }
}

/// The locale settings of the running application.
///
/// When no provider loaded the [`LocaleConfig`] section (through [`crate::configure`]), and
/// outside an application (a unit test), the settings come from the process environment.
pub fn config() -> LocaleConfig {
    Context::current()
        .and_then(|_| laravel::config().get::<LocaleConfig>().cloned())
        .unwrap_or_else(from_process_env)
}

/// `APP_LOCALE`, `APP_FALLBACK_LOCALE` and `APP_SUPPORTED_LOCALES` from the process environment.
fn from_process_env() -> LocaleConfig {
    let env: Env = ["APP_LOCALE", "APP_FALLBACK_LOCALE", "APP_SUPPORTED_LOCALES"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok().map(|value| (key, value)))
        .collect();
    LocaleConfig::from_env(&env)
}

/// The current locale: the one [`using`] runs with, else the one [`set`] chose in this
/// context, else `APP_LOCALE`, else `APP_FALLBACK_LOCALE`, else [`DEFAULT_LOCALE`].
///
/// A source whose value isn't [valid](is_valid) (a hidden context value from a queued job's
/// payload, a malformed `APP_LOCALE`) is skipped, so the current locale never names a path.
pub fn current() -> String {
    if let Some(locale) = scoped() {
        return locale;
    }

    if Context::current().is_some()
        && let Some(locale) = context::get_hidden::<String>(CONTEXT_KEY)
        && is_valid(&locale)
    {
        return locale;
    }

    let config = config();
    first_valid([config.locale, config.fallback_locale])
}

/// The locale the innermost [`using`] callback on this thread runs with, or `None` outside one.
///
/// Code that reads the locale later (a future polled after the callback returned) takes this
/// snapshot first, so an explicit [`using`] still wins over a locale it looks up afterwards.
pub fn scoped() -> Option<String> {
    OVERRIDES.with_borrow(|overrides| overrides.last().cloned())
}

/// The first valid locale of `candidates`, else [`DEFAULT_LOCALE`].
fn first_valid(candidates: impl IntoIterator<Item = String>) -> String {
    candidates
        .into_iter()
        .find(|locale| is_valid(locale))
        .unwrap_or_else(|| DEFAULT_LOCALE.to_owned())
}

/// Whether `locale` has the shape of a locale name: an ASCII letter, then letters, digits, `_`
/// or `-`, at most 35 characters (`en`, `pt_BR`, `zh-Hant-TW`).
///
/// [`set`] and [`using`] ignore anything else, so a locale taken from a request can never name a
/// path or grow without bound.
pub fn is_valid(locale: &str) -> bool {
    locale.len() <= MAX_LENGTH
        && locale.chars().next().is_some_and(|first| first.is_ascii_alphabetic())
        && locale
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The locale a missing translation falls back to (`APP_FALLBACK_LOCALE`), or [`DEFAULT_LOCALE`]
/// when that isn't [valid](is_valid).
pub fn fallback() -> String {
    first_valid([config().fallback_locale])
}

/// Sets the locale for the rest of the current request, job or command, and returns whether
/// it did.
///
/// It does nothing (and returns `false`) for a locale that isn't [valid](is_valid), and outside
/// a context (a plain unit test), where there is nowhere to keep it. Inside a [`using`]
/// callback, it changes the locale until the callback returns.
///
/// Tasks spawned with `laravel::task::spawn` share the context, and jobs dispatched afterwards
/// inherit the locale; see [the module docs](self#where-the-locale-travels).
pub fn set(locale: impl Into<String>) -> bool {
    let locale = locale.into();
    if !is_valid(&locale) {
        return false;
    }

    let scoped = OVERRIDES.with_borrow_mut(|overrides| match overrides.last_mut() {
        Some(current) => {
            current.clone_from(&locale);
            true
        }
        None => false,
    });
    if scoped {
        return true;
    }

    if Context::current().is_some() {
        context::add_hidden(CONTEXT_KEY, locale);
        return true;
    }
    false
}

/// Whether the current locale is `locale`.
pub fn is(locale: &str) -> bool {
    current() == locale
}

/// Runs `callback` with `locale` as the current locale, then restores the previous one, like
/// Laravel's `withLocale`.
///
/// Useful for a mail or notification written in the recipient's language. The locale applies
/// to the callback only: other tasks of the same request keep theirs, the previous locale comes
/// back even when the callback panics, and a [`set`] inside the callback ends with it. A locale
/// that isn't [valid](is_valid) is ignored, so the callback runs in the current locale.
pub fn using<T>(locale: &str, callback: impl FnOnce() -> T) -> T {
    if !is_valid(locale) {
        return callback();
    }

    OVERRIDES.with_borrow_mut(|overrides| overrides.push(locale.to_owned()));
    let _restore = Restore;
    callback()
}

/// Pops the [`using`] override when its callback returns or unwinds.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        OVERRIDES.with_borrow_mut(Vec::pop);
    }
}

/// Picks the best locale from an `Accept-Language` header value among `supported`.
///
/// Quality values are honoured (`sk;q=0.8, en;q=0.9` prefers `en`); the parameter name is
/// case-insensitive (`Q=`), and a weight above 1 counts as 1. `-` and `_` are the same
/// (`pt-BR` picks a supported `pt_BR`), letter case doesn't matter, and a regional tag matches
/// its language (`sk-SK` picks `sk`). A bare language doesn't pick a regional locale (`en` never
/// picks `en_US`). Returns `None` when nothing in the header is supported.
pub fn preferred(accept_language: &str, supported: &[String]) -> Option<String> {
    let mut candidates: Vec<(f32, usize, String)> = accept_language
        .split(',')
        .enumerate()
        .filter_map(|(position, part)| {
            let mut pieces = part.trim().split(';');
            let tag = normalise(pieces.next()?.trim());
            if tag.is_empty() {
                return None;
            }
            let quality = pieces
                .find_map(|piece| {
                    let (name, value) = piece.split_once('=')?;
                    name.trim().eq_ignore_ascii_case("q").then_some(value)
                })
                .map_or(Some(1.0), |value| value.trim().parse::<f32>().ok())?
                .clamp(0.0, 1.0);
            (quality > 0.0).then_some((quality, position, tag))
        })
        .collect();

    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));

    candidates.into_iter().find_map(|(_, _, tag)| {
        let language = tag.split('_').next().unwrap_or(&tag);
        supported
            .iter()
            .find(|locale| normalise(locale) == tag)
            .or_else(|| supported.iter().find(|locale| normalise(locale) == language))
            .cloned()
    })
}

/// A locale tag compared without letter case, with `-` read as `_`.
fn normalise(tag: &str) -> String {
    tag.trim().to_ascii_lowercase().replace('-', "_")
}

/// Middleware that sets the locale from the request's `Accept-Language` header.
///
/// ```no_run
/// use laravel::Application;
/// use package_toolkit_for_rust_laravel::locale::set_locale_from_request;
///
/// Application::configure().with_middleware(|middleware, _| {
///     middleware.web(|web| {
///         web.append(set_locale_from_request);
///     });
/// });
/// ```
#[middleware]
pub async fn set_locale_from_request(request: Request, next: Next) -> Response {
    if let Some(header) = request.header("accept-language")
        && let Some(locale) = preferred(header, &config().supported())
    {
        set(locale);
    }

    next.run(request).await
}
