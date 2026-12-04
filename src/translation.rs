//! Translations for packages and applications.
//!
//! Laravel Rust has no localization yet, so packages register their language files here. A
//! package embeds its `resources/lang` directory and registers it under a namespace:
//!
//! ```text
//! resources/lang/en/messages.json   {"not_found": "Comment :id was not found."}
//! resources/lang/sk/messages.json   {"not_found": "Komentár :id sa nenašiel."}
//! ```
//!
//! ```ignore
//! use package_toolkit_for_rust_laravel::translation;
//!
//! static LANG: laravel::embed::Embedded = laravel::embed!("resources/lang");
//!
//! translation::register("comments", &LANG);
//!
//! let message = translation::trans_with("comments::messages.not_found", &[("id", "42")]);
//! ```
//!
//! Keys are `namespace::group.path.to.line`. A key without `::` reads the application's own
//! files, registered with [`register_app`]: first the flat `<locale>.json` file (keyed by the
//! whole string, like Laravel's JSON translations), then `<locale>/<group>.json`.
//!
//! An application overrides a package line by placing it in its own files under
//! `vendor/<namespace>/<locale>/<group>.json`. A line missing in the current locale falls back to
//! the fallback locale, then to the key itself.
//!
//! Lines may hold `:placeholders` (`:name`, `:Name` capitalised, `:NAME` upper-cased) and
//! Laravel's plural syntax for [`choice`] (`{0} None|{1} One|[2,*] Many`, or plain `One|Many`).
//! The files use the same JSON shape that `parity.sh` exports from the PHP twin's
//! `resources/lang/<locale>/<group>.php`, so both packages share one set of keys.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, RwLock};

use laravel::embed::Embedded;
use serde_json::Value;

use crate::locale;

/// The namespace the application's own files are registered under.
pub const APP_NAMESPACE: &str = "*";

static SOURCES: LazyLock<RwLock<HashMap<String, &'static Embedded>>> = LazyLock::new(Default::default);
/// Parsed files, keyed by `(namespace, path)`. `None` remembers a file that doesn't exist.
type FileCache = HashMap<(String, String), Option<Arc<Value>>>;

static FILES: LazyLock<RwLock<FileCache>> = LazyLock::new(Default::default);

/// Registers a package's language files under `namespace`.
///
/// Registering a namespace again replaces its files. Call it from the provider's `register`
/// method.
pub fn register(namespace: &str, files: &'static Embedded) {
    write(&SOURCES).insert(namespace.to_owned(), files);
    write(&FILES).retain(|(source, _), _| source != namespace);
}

/// Registers the application's own language files (its `lang` directory).
pub fn register_app(files: &'static Embedded) {
    register(APP_NAMESPACE, files);
}

/// Whether a namespace has files registered.
pub fn is_registered(namespace: &str) -> bool {
    read(&SOURCES).contains_key(namespace)
}

/// Translates `key` in the current locale.
pub fn trans(key: &str) -> String {
    trans_with(key, &[])
}

/// Translates `key` in the current locale, replacing `:placeholders`.
pub fn trans_with(key: &str, replace: &[(&str, &str)]) -> String {
    trans_in(&locale::current(), key, replace)
}

/// Translates `key` in `locale`, replacing `:placeholders`.
///
/// Falls back to the fallback locale, then returns `key` unchanged.
pub fn trans_in(locale: &str, key: &str, replace: &[(&str, &str)]) -> String {
    let line = line(key, locale).or_else(|| {
        let fallback = locale::fallback();
        (fallback != locale).then(|| line(key, &fallback)).flatten()
    });

    match line {
        Some(line) => make_replacements(&line, replace),
        None => key.to_owned(),
    }
}

/// Translates a line with plural forms for `count`, replacing `:placeholders` (and `:count`).
pub fn choice(key: &str, count: i64, replace: &[(&str, &str)]) -> String {
    choice_in(&locale::current(), key, count, replace)
}

/// [`choice`] in a given locale.
pub fn choice_in(locale: &str, key: &str, count: i64, replace: &[(&str, &str)]) -> String {
    let fallback = locale::fallback();
    let (line, used_locale) = match line(key, locale) {
        Some(line) => (line, locale.to_owned()),
        None => match (fallback != locale).then(|| line(key, &fallback)).flatten() {
            Some(line) => (line, fallback),
            None => return key.to_owned(),
        },
    };

    let count_text = count.to_string();
    let mut replacements: Vec<(&str, &str)> = replace.to_vec();
    if !replacements.iter().any(|(name, _)| *name == "count") {
        replacements.push(("count", &count_text));
    }

    make_replacements(&select_plural(&line, count, &used_locale), &replacements)
}

/// Whether `key` has a line in the current locale or the fallback locale.
pub fn has(key: &str) -> bool {
    let current = locale::current();
    line(key, &current).is_some() || line(key, &locale::fallback()).is_some()
}

/// Whether `key` has a line in exactly `locale`, without falling back.
pub fn has_for_locale(key: &str, locale: &str) -> bool {
    line(key, locale).is_some()
}

/// The raw line for `key` in exactly `locale`, without falling back or replacing anything.
///
/// A key that names a group of lines rather than a line is a miss.
pub fn line(key: &str, locale: &str) -> Option<String> {
    let (namespace, rest) = match key.split_once("::") {
        Some((namespace, rest)) => (namespace, rest),
        None => (APP_NAMESPACE, key),
    };

    if namespace == APP_NAMESPACE {
        if let Some(line) = file(APP_NAMESPACE, &format!("{locale}.json"))
            .and_then(|lines| lines.get(rest).and_then(Value::as_str).map(str::to_owned))
        {
            return Some(line);
        }

        return grouped(APP_NAMESPACE, "", locale, rest);
    }

    grouped(APP_NAMESPACE, &format!("vendor/{namespace}/"), locale, rest)
        .or_else(|| grouped(namespace, "", locale, rest))
}

/// Every line key of `namespace`'s `group` in `locale`, flattened with dots and sorted.
///
/// Tests use it to pin that `en` and `sk` hold the same keys.
pub fn keys(namespace: &str, locale: &str, group: &str) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(lines) = file(namespace, &format!("{locale}/{group}.json")) {
        flatten("", &lines, &mut keys);
    }
    keys.sort();
    keys
}

/// The placeholders (`:name`) a line uses, sorted and without duplicates.
pub fn placeholders(line: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut rest = line;
    while let Some(index) = rest.find(':') {
        let after = &rest[index + 1..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            found.push(name.to_ascii_lowercase());
        }
        rest = &after[name.len()..];
    }
    found.sort();
    found.dedup();
    found
}

fn grouped(namespace: &str, prefix: &str, locale: &str, key: &str) -> Option<String> {
    let (group, path) = key.split_once('.')?;
    let lines = file(namespace, &format!("{prefix}{locale}/{group}.json"))?;
    let mut value: &Value = &lines;
    for segment in path.split('.') {
        value = value.get(segment)?;
    }
    value.as_str().map(str::to_owned)
}

fn file(namespace: &str, path: &str) -> Option<Arc<Value>> {
    let cache_key = (namespace.to_owned(), path.to_owned());
    if let Some(cached) = read(&FILES).get(&cache_key) {
        return cached.clone();
    }

    let parsed = read(&SOURCES)
        .get(namespace)
        .and_then(|files| files.get(path))
        .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
        .map(Arc::new);

    write(&FILES).insert(cache_key, parsed.clone());
    parsed
}

fn flatten(prefix: &str, value: &Value, keys: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten(&path, value, keys);
            }
        }
        _ => keys.push(prefix.to_owned()),
    }
}

/// Replaces `:name`, `:Name` and `:NAME` placeholders, longest names first.
pub fn make_replacements(line: &str, replace: &[(&str, &str)]) -> String {
    let mut sorted: Vec<&(&str, &str)> = replace.iter().collect();
    sorted.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));

    let mut result = line.to_owned();
    for (name, value) in sorted {
        result = result
            .replace(&format!(":{}", name.to_uppercase()), &value.to_uppercase())
            .replace(&format!(":{}", capitalise(name)), &capitalise(value))
            .replace(&format!(":{name}"), value);
    }
    result
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Picks the plural form of `line` for `count`, as Laravel's message selector does.
pub fn select_plural(line: &str, count: i64, locale: &str) -> String {
    let segments: Vec<&str> = line.split('|').collect();

    for segment in &segments {
        if let Some(text) = explicit_match(segment.trim(), count) {
            return text;
        }
    }

    let stripped: Vec<String> = segments.iter().map(|segment| strip_condition(segment.trim())).collect();
    let index = plural_index(locale, count);

    stripped
        .get(index)
        .or_else(|| stripped.first())
        .cloned()
        .unwrap_or_default()
}

fn explicit_match(segment: &str, count: i64) -> Option<String> {
    let (condition, text) = split_condition(segment)?;

    if let Some(inner) = condition.strip_prefix('{').and_then(|c| c.strip_suffix('}')) {
        return inner
            .split(',')
            .any(|value| value.trim().parse::<i64>().ok() == Some(count))
            .then(|| text.to_owned());
    }

    let inner = condition.strip_prefix('[')?.strip_suffix(']')?;
    let (from, to) = inner.split_once(',')?;
    let lower_ok = from.trim() == "*" || from.trim().parse::<i64>().is_ok_and(|from| count >= from);
    let upper_ok = to.trim() == "*" || to.trim().parse::<i64>().is_ok_and(|to| count <= to);

    (lower_ok && upper_ok).then(|| text.to_owned())
}

fn split_condition(segment: &str) -> Option<(&str, &str)> {
    let close = match segment.chars().next()? {
        '{' => '}',
        '[' => ']',
        _ => return None,
    };
    let end = segment.find(close)?;
    Some((&segment[..=end], segment[end + 1..].trim_start()))
}

fn strip_condition(segment: &str) -> String {
    split_condition(segment).map_or_else(|| segment.to_owned(), |(_, text)| text.to_owned())
}

/// The plural form index for `count` in `locale` (Laravel's rules for the locales we ship,
/// English-style for the rest).
fn plural_index(locale: &str, count: i64) -> usize {
    let language = locale.split(['-', '_']).next().unwrap_or(locale).to_ascii_lowercase();
    let n = count.unsigned_abs();

    match language.as_str() {
        "sk" | "cs" => match n {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
        "fr" | "pt" => usize::from(n > 1),
        _ => usize::from(n != 1),
    }
}

fn read<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(std::sync::PoisonError::into_inner)
}
