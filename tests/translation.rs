//! Tests for translation.

use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::{locale, translation};

static LANG: laravel::embed::Embedded = laravel::embed!("tests/fixtures/lang");
static APP: laravel::embed::Embedded = laravel::embed!("tests/fixtures/app");

fn setup() {
    translation::register("demo", &LANG);
    translation::register_app(&APP);
}

fn create() -> Application {
    setup();
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_LOCALE", "en"), ("APP_FALLBACK_LOCALE", "en")])
        .with_config(package_toolkit_for_rust_laravel::configure)
        .create()
}

#[test]
fn translates_in_an_explicit_locale_and_replaces_placeholders() {
    setup();
    assert_eq!(
        translation::trans_in("en", "demo::messages.welcome", &[("name", "Ada")]),
        "Welcome, Ada!"
    );
    assert_eq!(
        translation::trans_in("sk", "demo::messages.nested.deep.line", &[]),
        "Hlboký riadok"
    );
    assert_eq!(
        translation::trans_in("en", "demo::messages.shout", &[("name", "ada")]),
        "Hello ADA and Ada"
    );
}

#[test]
fn a_missing_line_falls_back_then_returns_the_key() {
    setup();
    assert_eq!(
        translation::trans_in("sk", "demo::messages.only_en", &[]),
        "Only in English"
    );
    assert_eq!(
        translation::trans_in("sk", "demo::messages.nope", &[]),
        "demo::messages.nope"
    );
    assert_eq!(
        translation::trans_in("sk", "demo::messages.nested", &[]),
        "demo::messages.nested"
    );
}

#[test]
fn the_application_overrides_a_package_line() {
    setup();
    assert_eq!(
        translation::trans_in("sk", "demo::messages.welcome", &[("name", "Ada")]),
        "Ahoj z aplikácie, Ada!"
    );
}

#[test]
fn application_lines_come_from_json_then_groups() {
    setup();
    assert_eq!(translation::line("Paid", "sk").as_deref(), Some("Zaplatené"));
    assert_eq!(
        translation::line("enums.order_status.pending", "sk").as_deref(),
        Some("Čaká na platbu")
    );
    assert_eq!(translation::line("Paid", "en"), None);
}

#[test]
fn plural_forms_follow_the_locale() {
    setup();
    assert_eq!(
        translation::choice_in("en", "demo::messages.apples", 0, &[]),
        "No apples"
    );
    assert_eq!(
        translation::choice_in("en", "demo::messages.apples", 1, &[]),
        "One apple"
    );
    assert_eq!(
        translation::choice_in("en", "demo::messages.apples", 7, &[]),
        "7 apples"
    );
    assert_eq!(translation::choice_in("en", "demo::messages.items", 1, &[]), "One item");
    assert_eq!(translation::choice_in("en", "demo::messages.items", 3, &[]), "3 items");
    assert_eq!(
        translation::choice_in("sk", "demo::messages.items", 1, &[]),
        "Jedna položka"
    );
    assert_eq!(
        translation::choice_in("sk", "demo::messages.items", 3, &[]),
        "3 položky"
    );
    assert_eq!(
        translation::choice_in("sk", "demo::messages.items", 5, &[]),
        "5 položiek"
    );
}

#[test]
fn keys_and_placeholders_support_parity_tests() {
    setup();
    let en = translation::keys("demo", "en", "messages");
    let sk = translation::keys("demo", "sk", "messages");
    assert!(en.contains(&"nested.deep.line".to_owned()));
    assert_eq!(
        en.iter().filter(|key| !sk.contains(key)).collect::<Vec<_>>(),
        vec!["only_en"]
    );
    assert_eq!(
        translation::placeholders("Hi :name, :NAME and :count at 10:30"),
        vec!["NAME", "count", "name"]
    );
}

#[test]
fn a17_placeholders_match_the_php_regex() {
    // PHP's TranslationsTest: `/:([A-Za-z_][A-Za-z0-9_]*)/`, case-sensitive, `_` may lead.
    assert_ne!(
        translation::placeholders("Hello :name"),
        translation::placeholders("Ahoj :NAME")
    );
    assert_eq!(translation::placeholders("Id :_id"), vec!["_id"]);
    assert_eq!(
        translation::placeholders("a::b :x1 :1x :é :Name"),
        vec!["Name", "b", "x1"]
    );
}

#[laravel::test(app = create)]
#[allow(clippy::unused_async)]
async fn the_current_locale_drives_trans(app: Application) {
    let _ = &app;
    assert_eq!(locale::current(), "en");
    assert_eq!(
        translation::trans_with("demo::messages.welcome", &[("name", "Ada")]),
        "Welcome, Ada!"
    );

    locale::set("sk");
    assert!(locale::is("sk"));
    assert_eq!(
        translation::trans_with("demo::messages.welcome", &[("name", "Ada")]),
        "Ahoj z aplikácie, Ada!"
    );
    assert!(translation::has("demo::messages.only_en"));
    assert!(!translation::has_for_locale("demo::messages.only_en", "sk"));

    let english = locale::using("en", || translation::trans("demo::messages.nested.deep.line"));
    assert_eq!(english, "Deep line");
    assert_eq!(locale::current(), "sk");
}

#[test]
fn registration_can_be_replaced_and_inspected() {
    static OTHER: laravel::embed::Embedded = laravel::embed!("tests/fixtures/app");
    translation::register("replaceable", &LANG);
    assert!(translation::is_registered("replaceable"));
    assert_eq!(
        translation::line("replaceable::messages.only_en", "en").as_deref(),
        Some("Only in English")
    );
    translation::register("replaceable", &OTHER);
    assert_eq!(translation::line("replaceable::messages.only_en", "en"), None);
    assert!(!translation::is_registered("never-registered"));
}

#[test]
fn choice_falls_back_and_keeps_an_explicit_count() {
    setup();
    assert_eq!(
        translation::choice_in("sk", "demo::messages.missing", 2, &[]),
        "demo::messages.missing"
    );
    assert_eq!(
        translation::choice_in("de", "demo::messages.items", 2, &[("count", "two")]),
        "two items"
    );
    assert_eq!(
        translation::select_plural("{0} none|[1,5] few|[6,*] many", 6, "en"),
        "many"
    );
    assert_eq!(
        translation::select_plural("{0} none|[1,5] few|[6,*] many", 3, "en"),
        "few"
    );
    assert_eq!(translation::select_plural("{1,2} small|many", 2, "en"), "small");
    assert_eq!(translation::select_plural("un|plusieurs", 1, "fr"), "un");
    assert_eq!(translation::select_plural("only", 9, "en"), "only");
    assert_eq!(
        translation::make_replacements(":a :ab", &[("a", "x"), ("ab", "y")]),
        "x y"
    );
    assert_eq!(translation::make_replacements(":name", &[("name", "")]), "");
}

#[laravel::test(app = create)]
#[allow(clippy::unused_async)]
async fn choice_uses_the_current_locale(app: Application) {
    let _ = &app;
    locale::set("sk");
    assert_eq!(translation::choice("demo::messages.items", 2, &[]), "2 položky");
    assert_eq!(translation::choice("demo::messages.only_en", 1, &[]), "Only in English");
}

static BROKEN: laravel::embed::Embedded = laravel::embed!("tests/fixtures/broken-lang");
static SCALAR: laravel::embed::Embedded = laravel::embed!("tests/fixtures/scalar-lang");
static PARITY: laravel::embed::Embedded = laravel::embed!("tests/fixtures/parity/package");
static RACE_A: laravel::embed::Embedded = laravel::embed!("tests/fixtures/race-a");
static RACE_B: laravel::embed::Embedded = laravel::embed!("tests/fixtures/race-b");

#[test]
fn b5_lookups_never_grow_the_cache() {
    translation::register("bounded", &LANG);
    let _ = translation::trans_in("en", "bounded::messages.welcome", &[]);
    let before = translation::__file_count("bounded");
    for i in 0..10_000 {
        let _ = translation::trans_in(&format!("xx{i}"), "bounded::messages.welcome", &[]);
        let _ = translation::trans_in("en", &format!("bounded::group{i}.line"), &[]);
    }
    assert_eq!(translation::__file_count("bounded"), before);
}

#[test]
#[should_panic(expected = "`broken` language file `en/bad.json` is not valid JSON")]
fn b9_a_malformed_language_file_fails_at_register() {
    translation::register("broken", &BROKEN);
}

#[test]
#[should_panic(expected = "`scalar` language file `en/m.json` must hold a JSON object or array")]
fn b9_a_language_file_without_lines_fails_at_register() {
    translation::register("scalar", &SCALAR);
}

#[test]
fn a5_keys_flatten_lists_by_index() {
    translation::register("keys", &PARITY);
    let keys = translation::keys("keys", "en", "messages");
    assert!(keys.contains(&"list.0".to_owned()), "{keys:?}");
    assert!(keys.contains(&"list.1".to_owned()), "{keys:?}");
    assert!(!keys.contains(&"list".to_owned()), "{keys:?}");
    assert_eq!(keys.iter().filter(|key| *key == "a.b").count(), 1, "{keys:?}");
}

#[test]
fn a10_a_lookup_racing_register_never_keeps_replaced_files() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let mut stale = 0;
    for round in 0..2000 {
        let namespace = format!("race{round}");
        translation::register(&namespace, &RACE_A);
        let stop = Arc::new(AtomicBool::new(false));
        let readers: Vec<_> = (0..4)
            .map(|_| {
                let namespace = namespace.clone();
                let stop = Arc::clone(&stop);
                std::thread::spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let _ = translation::trans_in("en", &format!("{namespace}::m.line"), &[]);
                    }
                })
            })
            .collect();
        std::thread::yield_now();
        translation::register(&namespace, &RACE_B);
        stop.store(true, Ordering::Relaxed);
        for reader in readers {
            reader.join().unwrap();
        }
        if translation::trans_in("en", &format!("{namespace}::m.line"), &[]) != "B" {
            stale += 1;
        }
    }
    assert_eq!(stale, 0, "{stale} of 2000 namespaces kept the replaced files");
}

#[test]
fn get_in_looks_up_like_trans_without_replacing() {
    translation::register("getin", &PARITY);
    assert_eq!(
        translation::get_in("sk", "getin::messages.only_en").as_deref(),
        Some("Only in English")
    );
    assert_eq!(translation::get_in("en", "getin::messages.nope"), None);
    assert_eq!(
        translation::get_in("sk", "getin::messages.list.1").as_deref(),
        Some("Jedna")
    );
    assert_eq!(
        translation::get_in("../en", "getin::messages.only_en").as_deref(),
        Some("Only in English")
    );
    assert_eq!(translation::line("getin::messages.only_en", "../en"), None);
}

static UPPER: laravel::embed::Embedded = laravel::embed!("tests/fixtures/upper-lang");

#[test]
fn cr5_only_lower_case_json_files_are_language_files() {
    // `en/messages.JSON` is never looked up (Laravel reads exactly `.php`), so it is not parsed
    // either: a broken one must not stop the boot.
    translation::register("upper", &UPPER);
    assert_eq!(
        translation::trans_in("en", "upper::messages.hi", &[]),
        "upper::messages.hi"
    );
}
