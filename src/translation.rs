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
//! Lookups follow Laravel's `Translator`:
//!
//! - Keys are `namespace::group.path.to.line`. A key without `::` reads the application's own
//!   files, registered with [`register_app`].
//! - The application's flat `<locale>.json` file (keyed by the whole string, namespaced keys
//!   included) is read first, and **only in the requested locale**, as Laravel does.
//! - Then `<locale>/<group>.json`, in the requested locale and then the fallback locale. A path
//!   matches a literal dotted key first (`{"a.b": ..}`), then walks nested objects and lists
//!   (`list.0`).
//! - An application overrides a package's lines with `vendor/<namespace>/<locale>/<group>.json`
//!   in its own files, merged over the package's file like Laravel's `array_replace_recursive`.
//! - A key with no line is used as the line itself, so `trans_with("Hello :name", ..)` still
//!   replaces `:name`.
//!
//! Lines may hold `:placeholders` (`:name`, `:Name` capitalised, `:NAME` upper-cased), replaced
//! in one pass like Laravel's `makeReplacements`, and Laravel's plural syntax for [`choice`]
//! (`{0} None|{1} One|[2,*] Many`, or plain `One|Many`), with Laravel's plural rules for every
//! locale it knows. The files use the same JSON shape that `parity.sh` exports from the PHP twin's
//! `resources/lang/<locale>/<group>.php`, so both packages share one set of keys.
//!
//! # A process-wide registry
//!
//! Registered files live in one registry per process, not per application: every
//! `Application` in the process (several in one test binary, for example) reads the same
//! files, and registering a namespace again replaces it for all of them. Register the same
//! files from every application, as service providers do, and this never shows.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, RwLock};

use laravel::embed::Embedded;
// `Embedded` only exposes a lookup by path. Its file list, needed to read every file once at
// registration, is on this trait of laravel-rust's own core crate (pinned by laravel-rust).
use laravel_core::embed::EmbeddedInternals;
use serde_json::{Map, Value};

use crate::locale;

/// The namespace the application's own files are registered under.
pub const APP_NAMESPACE: &str = "*";

/// Parsed language files, keyed by their path (`en/messages.json`, `sk.json`).
type Files = HashMap<String, Arc<Value>>;

#[derive(Default)]
struct Catalog {
    /// Each namespace's files as registered.
    sources: HashMap<String, Files>,
    /// What lookups read: a package's files with the application's `vendor/<namespace>/`
    /// overrides merged in, and the application's own files.
    resolved: HashMap<String, Files>,
}

/// Lookups only read the catalog, so its size is bounded by the files that exist. `register`
/// replaces a namespace under the write lock, so no lookup can keep a replaced file.
static CATALOG: LazyLock<RwLock<Catalog>> = LazyLock::new(Default::default);

/// Registers a package's language files under `namespace`.
///
/// Registering a namespace again replaces its files, for every application in the process (see
/// [the module docs](self#a-process-wide-registry)). Call it from the provider's `register`
/// method. Every `.json` file is read here, once; other files are ignored.
///
/// # Panics
///
/// Panics when a `.json` file isn't valid JSON, or holds something other than an object or a
/// list of lines. Language files are compiled into the binary, so a broken one is a packaging
/// bug: it stops the application at boot, naming the namespace and the file, instead of
/// silently showing keys (Laravel's loader throws for it too).
pub fn register(namespace: &str, files: &'static Embedded) {
    let parsed = parse(namespace, files);

    let mut catalog = write(&CATALOG);
    catalog.sources.insert(namespace.to_owned(), parsed);
    if namespace == APP_NAMESPACE {
        let namespaces: Vec<String> = catalog.sources.keys().cloned().collect();
        for namespace in namespaces {
            catalog.resolve(&namespace);
        }
    } else {
        catalog.resolve(namespace);
    }
}

/// Registers the application's own language files (its `lang` directory).
///
/// # Panics
///
/// Panics on a broken language file, as [`register`] does.
pub fn register_app(files: &'static Embedded) {
    register(APP_NAMESPACE, files);
}

/// Whether a namespace has files registered.
pub fn is_registered(namespace: &str) -> bool {
    read(&CATALOG).sources.contains_key(namespace)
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
/// Reads the JSON line in `locale`, then the group line in `locale` and in the fallback locale.
/// Without a line, `key` itself is the line, so its placeholders are still replaced.
pub fn trans_in(locale: &str, key: &str, replace: &[(&str, &str)]) -> String {
    let line = get_in(locale, key).unwrap_or_else(|| key.to_owned());
    make_replacements(&line, replace)
}

/// The line `key` translates to in `locale`, without replacing anything: Laravel's lookup
/// order, as in [`trans_in`], but `None` when no file has the line.
///
/// A JSON line that is empty (or `"0"`) reads as the key, as Laravel's `get` does.
pub fn get_in(locale: &str, key: &str) -> Option<String> {
    if let Some(line) = json_line(key, locale) {
        return Some(if line.is_empty() || line == "0" {
            key.to_owned()
        } else {
            line
        });
    }

    group_line(key, locale).or_else(|| {
        let fallback = locale::fallback();
        (fallback != locale).then(|| group_line(key, &fallback)).flatten()
    })
}

/// Translates a line with plural forms for `count`, replacing `:placeholders` (and `:count`).
pub fn choice(key: &str, count: i64, replace: &[(&str, &str)]) -> String {
    choice_in(&locale::current(), key, count, replace)
}

/// [`choice`] in a given locale.
///
/// As in Laravel, the line (and its plural rules) come from `locale` when it has the line, and
/// from the fallback locale otherwise. Without a line, `key` itself is split into plural forms.
pub fn choice_in(locale: &str, key: &str, count: i64, replace: &[(&str, &str)]) -> String {
    let locale = if has_for_locale(key, locale) {
        locale.to_owned()
    } else {
        locale::fallback()
    };
    let line = get_in(&locale, key).unwrap_or_else(|| key.to_owned());

    let count_text = count.to_string();
    let mut replacements: Vec<(&str, &str)> = replace.to_vec();
    if !replacements.iter().any(|(name, _)| *name == "count") {
        replacements.push(("count", &count_text));
    }

    make_replacements(&select_plural(&line, count, &locale), &replacements)
}

/// Whether `key` has a line in the current locale (JSON or group) or a group line in the
/// fallback locale, as Laravel's `has`.
pub fn has(key: &str) -> bool {
    get_in(&locale::current(), key).is_some()
}

/// Whether `key` has a line in exactly `locale`, without falling back.
pub fn has_for_locale(key: &str, locale: &str) -> bool {
    line(key, locale).is_some()
}

/// The raw line for `key` in exactly `locale`: the JSON line, then the group line. It neither
/// falls back nor replaces anything.
///
/// A key that names a group of lines rather than a line is a miss.
pub fn line(key: &str, locale: &str) -> Option<String> {
    json_line(key, locale).or_else(|| group_line(key, locale))
}

/// Every line key of `namespace`'s `group` in `locale`, flattened with dots and sorted. List
/// items are keyed by index (`list.0`).
///
/// Tests use it to pin that `en` and `sk` hold the same keys.
pub fn keys(namespace: &str, locale: &str, group: &str) -> Vec<String> {
    let mut keys = Vec::new();
    if let Some(lines) = read(&CATALOG)
        .sources
        .get(namespace)
        .and_then(|files| files.get(&format!("{locale}/{group}.json")))
    {
        flatten("", lines, &mut keys);
    }
    keys.sort();
    keys.dedup();
    keys
}

/// The placeholders (`:name`) a line uses, sorted and without duplicates.
///
/// The PHP twins' `TranslationsTest` rule, `/:([A-Za-z_][A-Za-z0-9_]*)/`: case-sensitive (`:name`
/// and `:NAME` render differently) and a name may start with `_`.
pub fn placeholders(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut found: Vec<String> = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let starts_name = bytes[index] == b':'
            && bytes
                .get(index + 1)
                .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_');
        if !starts_name {
            index += 1;
            continue;
        }
        let start = index + 1;
        let end = start
            + bytes[start..]
                .iter()
                .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
                .count();
        found.push(line[start..end].to_owned());
        index = end;
    }
    found.sort();
    found.dedup();
    found
}

/// Replaces `:name`, `:Name` and `:NAME` placeholders, as Laravel's `makeReplacements`.
///
/// For each pair it sets `:Name` (the name and value with a title-cased first letter), `:NAME`
/// (both upper-cased) and `:name` (as given), in that order, so a later entry for the same
/// placeholder wins. The line is then scanned once, taking the longest placeholder at each
/// `:`, like PHP's `strtr`: text a value inserted is never scanned again, so a value holding
/// `:id` stays as it is.
pub fn make_replacements(line: &str, replace: &[(&str, &str)]) -> String {
    if replace.is_empty() {
        return line.to_owned();
    }

    let mut table: Vec<(String, String)> = Vec::with_capacity(replace.len() * 3);
    for (name, value) in replace {
        set_replacement(&mut table, format!(":{}", ucfirst(name)), ucfirst(value));
        set_replacement(&mut table, format!(":{}", name.to_uppercase()), value.to_uppercase());
        set_replacement(&mut table, format!(":{name}"), (*value).to_owned());
    }
    table.sort_by_key(|(needle, _)| std::cmp::Reverse(needle.len()));

    let mut result = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(index) = rest.find(':') {
        result.push_str(&rest[..index]);
        let tail = &rest[index..];
        if let Some((needle, value)) = table.iter().find(|(needle, _)| tail.starts_with(needle.as_str())) {
            result.push_str(value);
            rest = &tail[needle.len()..];
        } else {
            result.push(':');
            rest = &tail[1..];
        }
    }
    result.push_str(rest);
    result
}

/// Picks the plural form of `line` for `count`, as Laravel's `MessageSelector::choose` does.
///
/// A segment may start with a condition: `{n}` or `[n]` for exactly `n`, and `{a,b}` or `[a,b]`
/// for the range `a..=b`, where `*` is open-ended. Only digits, `-`, `.`, `*` and `,` count as a
/// condition, so `[Admin] One user` keeps its prefix. Without a matching condition, the form is
/// picked by `locale`'s plural rule; Laravel's table is matched exactly (`pt_BR`, not
/// `pt-BR`), and a locale missing from it uses the first form, as in Laravel.
pub fn select_plural(line: &str, count: i64, locale: &str) -> String {
    let segments: Vec<&str> = line.split('|').collect();

    for segment in &segments {
        if let Some(text) = extract(segment, count) {
            return php_trim(text).to_owned();
        }
    }

    let stripped: Vec<&str> = segments
        .iter()
        .map(|segment| split_condition(segment).map_or(*segment, |(_, text)| text))
        .collect();
    let index = plural_index(locale, count);

    stripped
        .get(index)
        .filter(|_| stripped.len() > 1)
        .or_else(|| stripped.first())
        .map_or_else(String::new, |text| (*text).to_owned())
}

#[doc(hidden)]
pub fn __file_count(namespace: &str) -> usize {
    read(&CATALOG).sources.get(namespace).map_or(0, HashMap::len)
}

impl Catalog {
    /// Rebuilds what lookups read for `namespace` from the registered sources.
    fn resolve(&mut self, namespace: &str) {
        let Some(own) = self.sources.get(namespace) else {
            return;
        };
        let mut files = own.clone();

        if namespace != APP_NAMESPACE
            && let Some(app) = self.sources.get(APP_NAMESPACE)
        {
            let prefix = format!("vendor/{namespace}/");
            for (path, overrides) in app {
                let Some(path) = path.strip_prefix(&prefix) else {
                    continue;
                };
                let merged = match files.get(path) {
                    Some(lines) => Arc::new(replace_recursive(lines, overrides)),
                    None => Arc::clone(overrides),
                };
                files.insert(path.to_owned(), merged);
            }
        }

        self.resolved.insert(namespace.to_owned(), files);
    }
}

fn parse(namespace: &str, files: &'static Embedded) -> Files {
    files
        .files()
        .filter(|(path, _)| {
            std::path::Path::new(path)
                .extension()
                // Exactly `.json`: lookups only build `<locale>/<group>.json` and `<locale>.json`
                // (as Laravel reads exactly `.php`), so a `.JSON` file would be parsed, never read.
                .is_some_and(|extension| extension == "json")
        })
        .map(|(path, bytes)| {
            let lines: Value = serde_json::from_slice(bytes)
                .unwrap_or_else(|error| panic!("the `{namespace}` language file `{path}` is not valid JSON: {error}"));
            assert!(
                lines.is_object() || lines.is_array(),
                "the `{namespace}` language file `{path}` must hold a JSON object or array of lines"
            );
            (path.to_owned(), Arc::new(lines))
        })
        .collect()
}

/// The line `key` has in the application's `<locale>.json`.
fn json_line(key: &str, locale: &str) -> Option<String> {
    if !locale::is_valid(locale) {
        return None;
    }
    lines(APP_NAMESPACE, &format!("{locale}.json"))?
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// The line `key` has in its group file in exactly `locale` (Laravel's `getLine`).
fn group_line(key: &str, locale: &str) -> Option<String> {
    if !locale::is_valid(locale) {
        return None;
    }
    // Laravel's `parseKey`: anything after a second `::` is dropped.
    let (namespace, rest) = match key.split_once("::") {
        Some((namespace, rest)) => (namespace, rest.split("::").next().unwrap_or(rest)),
        None => (APP_NAMESPACE, key),
    };
    let (group, item) = rest.split_once('.')?;
    let lines = lines(namespace, &format!("{locale}/{group}.json"))?;
    arr_get(&lines, item).and_then(Value::as_str).map(str::to_owned)
}

fn lines(namespace: &str, path: &str) -> Option<Arc<Value>> {
    read(&CATALOG).resolved.get(namespace)?.get(path).cloned()
}

/// Laravel's `Arr::get`: the literal key first, then a walk through the dotted path.
fn arr_get<'a>(lines: &'a Value, path: &str) -> Option<&'a Value> {
    if let Some(value) = child(lines, path) {
        return Some(value);
    }
    if !path.contains('.') {
        return None;
    }
    path.split('.').try_fold(lines, child)
}

/// One level down: an object's key, or a list's index written as PHP writes an integer key.
fn child<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map.get(key),
        Value::Array(list) => key
            .parse::<usize>()
            .ok()
            .filter(|index| index.to_string() == key)
            .and_then(|index| list.get(index)),
        _ => None,
    }
}

/// PHP's `array_replace_recursive` on two decoded language files (objects or lists).
fn replace_recursive(base: &Value, overrides: &Value) -> Value {
    match (base, overrides) {
        (Value::Array(base), Value::Array(overrides)) => {
            let mut merged = base.clone();
            for (index, value) in overrides.iter().enumerate() {
                match merged.get_mut(index) {
                    Some(slot) => *slot = merge_value(slot, value),
                    None => merged.push(value.clone()),
                }
            }
            Value::Array(merged)
        }
        (Value::Object(_) | Value::Array(_), Value::Object(_) | Value::Array(_)) => {
            let mut merged = as_map(base);
            for (key, value) in as_map(overrides) {
                let value = match merged.get(&key) {
                    Some(existing) => merge_value(existing, &value),
                    None => value,
                };
                merged.insert(key, value);
            }
            Value::Object(merged)
        }
        _ => overrides.clone(),
    }
}

fn merge_value(existing: &Value, value: &Value) -> Value {
    if (existing.is_object() || existing.is_array()) && (value.is_object() || value.is_array()) {
        replace_recursive(existing, value)
    } else {
        value.clone()
    }
}

/// A PHP array as a map: a list is keyed `"0"`, `"1"`, ….
fn as_map(value: &Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map.clone(),
        Value::Array(list) => list
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value.clone()))
            .collect(),
        _ => Map::new(),
    }
}

fn flatten(prefix: &str, value: &Value, keys: &mut Vec<String>) {
    let join = |key: &str| {
        if prefix.is_empty() {
            key.to_owned()
        } else {
            format!("{prefix}.{key}")
        }
    };
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                flatten(&join(key), value, keys);
            }
        }
        Value::Array(list) => {
            for (index, value) in list.iter().enumerate() {
                flatten(&join(&index.to_string()), value, keys);
            }
        }
        _ => keys.push(prefix.to_owned()),
    }
}

fn set_replacement(table: &mut Vec<(String, String)>, needle: String, value: String) {
    match table.iter_mut().find(|(existing, _)| *existing == needle) {
        Some(entry) => entry.1 = value,
        None => table.push((needle, value)),
    }
}

/// PHP's `mb_ucfirst`: the first character in title case, the rest unchanged.
fn ucfirst(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => {
            let mut result = title_case(first);
            result.push_str(chars.as_str());
            result
        }
        None => String::new(),
    }
}

/// A character's full title-case mapping. It equals the upper-case mapping except for the
/// characters below (generated by comparing PHP's `mb_ucfirst` with `mb_strtoupper` over every
/// code point).
fn title_case(character: char) -> String {
    let mapped: &str = match character {
        'ß' => "Ss",
        '\u{01C4}'..='\u{01C6}' => "\u{01C5}",
        '\u{01C7}'..='\u{01C9}' => "\u{01C8}",
        '\u{01CA}'..='\u{01CC}' => "\u{01CB}",
        '\u{01F1}'..='\u{01F3}' => "\u{01F2}",
        '\u{0587}' => "\u{0535}\u{0582}",
        // Georgian letters have no title case: they stay as they are.
        '\u{10D0}'..='\u{10FA}' | '\u{10FD}'..='\u{10FF}' => return character.to_string(),
        // Greek letters with a iota subscript map to their own title-case form.
        '\u{1F80}'..='\u{1FAF}' => {
            return char::from_u32(u32::from(character) | 0x8).map_or_else(|| character.to_string(), String::from);
        }
        '\u{1FB2}' => "\u{1FBA}\u{0345}",
        '\u{1FB3}' | '\u{1FBC}' => "\u{1FBC}",
        '\u{1FB4}' => "\u{0386}\u{0345}",
        '\u{1FB7}' => "\u{0391}\u{0342}\u{0345}",
        '\u{1FC2}' => "\u{1FCA}\u{0345}",
        '\u{1FC3}' | '\u{1FCC}' => "\u{1FCC}",
        '\u{1FC4}' => "\u{0389}\u{0345}",
        '\u{1FC7}' => "\u{0397}\u{0342}\u{0345}",
        '\u{1FF2}' => "\u{1FFA}\u{0345}",
        '\u{1FF3}' | '\u{1FFC}' => "\u{1FFC}",
        '\u{1FF4}' => "\u{038F}\u{0345}",
        '\u{1FF7}' => "\u{03A9}\u{0342}\u{0345}",
        '\u{FB00}' => "Ff",
        '\u{FB01}' => "Fi",
        '\u{FB02}' => "Fl",
        '\u{FB03}' => "Ffi",
        '\u{FB04}' => "Ffl",
        '\u{FB05}' | '\u{FB06}' => "St",
        '\u{FB13}' => "\u{0544}\u{0576}",
        '\u{FB14}' => "\u{0544}\u{0565}",
        '\u{FB15}' => "\u{0544}\u{056B}",
        '\u{FB16}' => "\u{054E}\u{0576}",
        '\u{FB17}' => "\u{0544}\u{056D}",
        _ => return character.to_uppercase().collect(),
    };
    mapped.to_owned()
}

/// `MessageSelector::extractFromString`: the segment's text when its condition matches.
fn extract(segment: &str, count: i64) -> Option<&str> {
    let (condition, text) = split_condition(segment)?;

    if let Some((from, to)) = condition.split_once(',') {
        let matched = (to == "*" && php_compare(count, from).is_ge())
            || (from == "*" && php_compare(count, to).is_le())
            || (php_compare(count, from).is_ge() && php_compare(count, to).is_le());
        if matched {
            return Some(text);
        }
    }

    php_compare(count, condition).is_eq().then_some(text)
}

/// Splits Laravel's condition prefix, `^\s*[{[]\s*([-?\d|*,.]*)\s*[}\]]`, off a segment.
fn split_condition(segment: &str) -> Option<(&str, &str)> {
    let rest = segment.trim_start_matches(is_pcre_space);
    let rest = rest.strip_prefix(['{', '['])?.trim_start_matches(is_pcre_space);
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '?' | '|' | '*' | ',' | '.')))
        .unwrap_or(rest.len());
    let (condition, rest) = rest.split_at(end);
    let text = rest.trim_start_matches(is_pcre_space).strip_prefix(['}', ']'])?;
    Some((condition, text))
}

/// PCRE's `\s` without the `u` flag.
fn is_pcre_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// PHP's `trim`.
fn php_trim(text: &str) -> &str {
    text.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{0B}'])
}

/// How PHP 8 compares an integer with a string: as numbers when the string is numeric, else as
/// strings (the integer written out).
fn php_compare(number: i64, text: &str) -> std::cmp::Ordering {
    if let Ok(integer) = text.parse::<i64>() {
        return number.cmp(&integer);
    }
    if is_php_numeric(text)
        && let Ok(float) = text.parse::<f64>()
    {
        #[allow(clippy::cast_precision_loss)] // PHP compares the integer as a float here too
        return (number as f64).total_cmp(&float);
    }
    number.to_string().as_str().cmp(text)
}

/// PHP's `is_numeric` for the characters a condition may hold (`-`, digits, `.`).
fn is_php_numeric(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let all_digits = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    (!whole.is_empty() || !fraction.is_empty()) && all_digits(whole) && all_digits(fraction)
}

/// `MessageSelector::getPluralIndex`: the plural form index for `count` in `locale`.
///
/// The locale is matched exactly, as Laravel matches it; unknown locales use form 0.
// One arm per rule of Laravel's table, kept whole (the first arm repeats the default) so it reads
// side by side with `MessageSelector.php`.
#[allow(clippy::too_many_lines, clippy::match_same_arms)]
fn plural_index(locale: &str, count: i64) -> usize {
    let n = count.unsigned_abs();
    let n10 = n % 10;
    let n100 = n % 100;

    match locale {
        "az" | "az_AZ" | "bo" | "bo_CN" | "bo_IN" | "dz" | "dz_BT" | "id" | "id_ID" | "ja" | "ja_JP" | "jv" | "ka"
        | "ka_GE" | "km" | "km_KH" | "kn" | "kn_IN" | "ko" | "ko_KR" | "ms" | "ms_MY" | "th" | "th_TH" | "tr"
        | "tr_CY" | "tr_TR" | "vi" | "vi_VN" | "zh" | "zh_CN" | "zh_HK" | "zh_SG" | "zh_TW" => 0,
        "af" | "af_ZA" | "bn" | "bn_BD" | "bn_IN" | "bg" | "bg_BG" | "ca" | "ca_AD" | "ca_ES" | "ca_FR" | "ca_IT"
        | "da" | "da_DK" | "de" | "de_AT" | "de_BE" | "de_CH" | "de_DE" | "de_LI" | "de_LU" | "el" | "el_CY"
        | "el_GR" | "en" | "en_AG" | "en_AU" | "en_BW" | "en_CA" | "en_DK" | "en_GB" | "en_HK" | "en_IE" | "en_IN"
        | "en_NG" | "en_NZ" | "en_PH" | "en_SG" | "en_US" | "en_ZA" | "en_ZM" | "en_ZW" | "eo" | "eo_US" | "es"
        | "es_AR" | "es_BO" | "es_CL" | "es_CO" | "es_CR" | "es_CU" | "es_DO" | "es_EC" | "es_ES" | "es_GT"
        | "es_HN" | "es_MX" | "es_NI" | "es_PA" | "es_PE" | "es_PR" | "es_PY" | "es_SV" | "es_US" | "es_UY"
        | "es_VE" | "et" | "et_EE" | "eu" | "eu_ES" | "eu_FR" | "fa" | "fa_IR" | "fi" | "fi_FI" | "fo" | "fo_FO"
        | "fur" | "fur_IT" | "fy" | "fy_DE" | "fy_NL" | "gl" | "gl_ES" | "gu" | "gu_IN" | "ha" | "ha_NG" | "he"
        | "he_IL" | "hu" | "hu_HU" | "is" | "is_IS" | "it" | "it_CH" | "it_IT" | "ku" | "ku_TR" | "lb" | "lb_LU"
        | "ml" | "ml_IN" | "mn" | "mn_MN" | "mr" | "mr_IN" | "nah" | "nb" | "nb_NO" | "ne" | "ne_NP" | "nl"
        | "nl_AW" | "nl_BE" | "nl_NL" | "nn" | "nn_NO" | "no" | "om" | "om_ET" | "om_KE" | "or" | "or_IN" | "pa"
        | "pa_IN" | "pa_PK" | "pap" | "pap_AN" | "pap_AW" | "pap_CW" | "ps" | "ps_AF" | "pt" | "pt_BR" | "pt_PT"
        | "so" | "so_DJ" | "so_ET" | "so_KE" | "so_SO" | "sq" | "sq_AL" | "sq_MK" | "sv" | "sv_FI" | "sv_SE" | "sw"
        | "sw_KE" | "sw_TZ" | "ta" | "ta_IN" | "ta_LK" | "te" | "te_IN" | "tk" | "tk_TM" | "ur" | "ur_IN" | "ur_PK"
        | "zu" | "zu_ZA" => usize::from(n != 1),
        "am" | "am_ET" | "bh" | "fil" | "fil_PH" | "fr" | "fr_BE" | "fr_CA" | "fr_CH" | "fr_FR" | "fr_LU" | "gun"
        | "hi" | "hi_IN" | "hy" | "hy_AM" | "ln" | "ln_CD" | "mg" | "mg_MG" | "nso" | "nso_ZA" | "ti" | "ti_ER"
        | "ti_ET" | "wa" | "wa_BE" | "xbr" => usize::from(n > 1),
        "be" | "be_BY" | "bs" | "bs_BA" | "hr" | "hr_HR" | "ru" | "ru_RU" | "ru_UA" | "sr" | "sr_ME" | "sr_RS"
        | "uk" | "uk_UA" => {
            if n10 == 1 && n100 != 11 {
                0
            } else if (2..=4).contains(&n10) && !(10..20).contains(&n100) {
                1
            } else {
                2
            }
        }
        "cs" | "cs_CZ" | "sk" | "sk_SK" => match n {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
        "ga" | "ga_IE" => match n {
            1 => 0,
            2 => 1,
            _ => 2,
        },
        "lt" | "lt_LT" => {
            if n10 == 1 && n100 != 11 {
                0
            } else if n10 >= 2 && !(10..20).contains(&n100) {
                1
            } else {
                2
            }
        }
        "sl" | "sl_SI" => match n100 {
            1 => 0,
            2 => 1,
            3 | 4 => 2,
            _ => 3,
        },
        "mk" | "mk_MK" => usize::from(n10 != 1),
        "mt" | "mt_MT" => {
            if n == 1 {
                0
            } else if n == 0 || (2..=10).contains(&n100) {
                1
            } else if (11..=19).contains(&n100) {
                2
            } else {
                3
            }
        }
        "lv" | "lv_LV" => {
            if n == 0 {
                0
            } else if n10 == 1 && n100 != 11 {
                1
            } else {
                2
            }
        }
        "pl" | "pl_PL" => {
            if n == 1 {
                0
            } else if (2..=4).contains(&n10) && !(12..=14).contains(&n100) {
                1
            } else {
                2
            }
        }
        "cy" | "cy_GB" => match n {
            1 => 0,
            2 => 1,
            8 | 11 => 2,
            _ => 3,
        },
        "ro" | "ro_RO" => {
            if n == 1 {
                0
            } else if n == 0 || (1..20).contains(&n100) {
                1
            } else {
                2
            }
        }
        "ar" | "ar_AE" | "ar_BH" | "ar_DZ" | "ar_EG" | "ar_IN" | "ar_IQ" | "ar_JO" | "ar_KW" | "ar_LB" | "ar_LY"
        | "ar_MA" | "ar_OM" | "ar_QA" | "ar_SA" | "ar_SD" | "ar_SS" | "ar_SY" | "ar_TN" | "ar_YE" => match n {
            0 => 0,
            1 => 1,
            2 => 2,
            _ if (3..=10).contains(&n100) => 3,
            _ if (11..=99).contains(&n100) => 4,
            _ => 5,
        },
        _ => 0,
    }
}

fn read<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(std::sync::PoisonError::into_inner)
}
