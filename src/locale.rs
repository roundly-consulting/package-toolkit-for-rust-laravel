//! The current locale.
//!
//! Each request, queued job and console command runs in its own context, so the locale set
//! for one request never leaks into another. Without a locale of its own, a context uses
//! `APP_LOCALE` (default `en`). Translations that miss in the current locale fall back to
//! `APP_FALLBACK_LOCALE` (default `en`).
//!
//! ```no_run
//! use package_toolkit_for_rust_laravel::locale;
//!
//! locale::set("sk");
//! assert_eq!(locale::current(), "sk");
//! ```
//!
//! To pick the locale from the `Accept-Language` header, add [`set_locale_from_request`] to
//! your application's `web` or `api` middleware. It only picks a locale listed in
//! `APP_SUPPORTED_LOCALES` (default: `APP_LOCALE` and `APP_FALLBACK_LOCALE`).

use laravel::config::Section;
use laravel::context::{self, Context};
use laravel::http::{Next, Request, Response, middleware};

/// The context key the current locale is kept under. Hidden, so it stays out of log lines.
const CONTEXT_KEY: &str = "roundly.locale";

/// The locale used when nothing else is configured.
pub const DEFAULT_LOCALE: &str = "en";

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
        locales.retain(|locale| !locale.is_empty());
        locales.dedup();
        locales
    }
}

/// The locale settings of the running application, or the defaults outside of one (for
/// example in a unit test without an `Application`).
pub fn config() -> LocaleConfig {
    match Context::current() {
        Some(_) => laravel::config().get::<LocaleConfig>().cloned().unwrap_or_default(),
        None => LocaleConfig::default(),
    }
}

/// The current locale: the one [`set`] chose in this context, otherwise `APP_LOCALE`.
pub fn current() -> String {
    if Context::current().is_some()
        && let Some(locale) = context::get_hidden::<String>(CONTEXT_KEY)
    {
        return locale;
    }

    config().locale
}

/// The locale a missing translation falls back to (`APP_FALLBACK_LOCALE`).
pub fn fallback() -> String {
    config().fallback_locale
}

/// Sets the locale for the rest of the current request, job or command.
///
/// Outside a context (a plain unit test), there is nowhere to keep it, so the call does
/// nothing.
pub fn set(locale: impl Into<String>) {
    if Context::current().is_some() {
        context::add_hidden(CONTEXT_KEY, locale.into());
    }
}

/// Whether the current locale is `locale`.
pub fn is(locale: &str) -> bool {
    current() == locale
}

/// Runs `callback` with `locale` as the current locale, then restores the previous one.
///
/// Useful for a mail or notification written in the recipient's language.
pub fn using<T>(locale: &str, callback: impl FnOnce() -> T) -> T {
    let previous = current();
    set(locale);
    let result = callback();
    set(previous);
    result
}

/// Picks the best locale from an `Accept-Language` header value among `supported`.
///
/// Quality values are honoured (`sk;q=0.8, en;q=0.9` prefers `en`), and a regional tag matches
/// its language (`sk-SK` picks `sk`). Returns `None` when nothing in the header is supported.
pub fn preferred(accept_language: &str, supported: &[String]) -> Option<String> {
    let mut candidates: Vec<(f32, usize, String)> = accept_language
        .split(',')
        .enumerate()
        .filter_map(|(position, part)| {
            let mut pieces = part.trim().split(';');
            let tag = pieces.next()?.trim().to_ascii_lowercase();
            if tag.is_empty() {
                return None;
            }
            let quality = pieces
                .find_map(|piece| piece.trim().strip_prefix("q="))
                .map_or(Some(1.0), |value| value.trim().parse::<f32>().ok())?;
            (quality > 0.0).then_some((quality, position, tag))
        })
        .collect();

    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));

    candidates.into_iter().find_map(|(_, _, tag)| {
        let language = tag.split(['-', '_']).next().unwrap_or(&tag).to_owned();
        supported
            .iter()
            .find(|locale| locale.eq_ignore_ascii_case(&tag))
            .or_else(|| supported.iter().find(|locale| locale.eq_ignore_ascii_case(&language)))
            .cloned()
    })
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
