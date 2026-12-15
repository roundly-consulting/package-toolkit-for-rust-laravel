//! Tests for locale.

use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale::{self, LocaleConfig, set_locale_from_request};

fn configure() -> laravel::foundation::ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_LOCALE", "en"), ("APP_SUPPORTED_LOCALES", "en,sk")])
        .with_config(package_toolkit_for_rust_laravel::configure)
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(set_locale_from_request);
            });
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/locale", async || locale::current());
            });
        })
}

fn create() -> Application {
    configure().create()
}

#[test]
fn outside_an_application_the_defaults_apply() {
    assert_eq!(locale::current(), "en");
    assert_eq!(locale::fallback(), "en");
    locale::set("sk");
    assert_eq!(locale::current(), "en");
}

#[test]
fn preferred_honours_quality_and_regions() {
    let supported = vec!["en".to_owned(), "sk".to_owned()];
    assert_eq!(
        locale::preferred("sk-SK,sk;q=0.9,en;q=0.8", &supported).as_deref(),
        Some("sk")
    );
    assert_eq!(
        locale::preferred("de, sk;q=0.5, en;q=0.9", &supported).as_deref(),
        Some("en")
    );
    assert_eq!(locale::preferred("de, fr", &supported), None);
    assert_eq!(locale::preferred("sk;q=0, en;q=0.1", &supported).as_deref(), Some("en"));
    assert_eq!(locale::preferred("", &supported), None);
}

#[test]
fn supported_defaults_to_the_locale_and_fallback() {
    let config = LocaleConfig {
        locale: "sk".into(),
        fallback_locale: "en".into(),
        supported_locales: vec![],
    };
    assert_eq!(config.supported(), vec!["sk", "en"]);
    let config = LocaleConfig {
        locale: "en".into(),
        fallback_locale: "en".into(),
        supported_locales: vec![" en".into(), "sk ".into()],
    };
    assert_eq!(config.supported(), vec!["en", "sk"]);
}

#[laravel::test(app = create)]
async fn the_middleware_picks_the_locale_from_the_header(app: Application) {
    app.get("/locale")
        .header("accept-language", "sk-SK,sk;q=0.9")
        .await
        .assert_ok()
        .assert_see("sk");
    app.get("/locale")
        .header("accept-language", "de")
        .await
        .assert_ok()
        .assert_see("en");
    app.get("/locale").await.assert_ok().assert_see("en");
}

#[laravel::test]
async fn app_locale_sets_the_starting_locale() {
    let app = configure().with_envs([("APP_LOCALE", "sk")]).create();
    app.get("/locale").await.assert_ok().assert_see("sk");
}

fn create_in_scope() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_LOCALE", "en"), ("APP_FALLBACK_LOCALE", "en")])
        .with_config(package_toolkit_for_rust_laravel::configure)
        .create()
}

#[laravel::test(app = create_in_scope)]
#[allow(clippy::unused_async)]
async fn b1_using_restores_the_locale_after_a_panic(app: Application) {
    let _ = &app;
    let result = std::panic::catch_unwind(|| locale::using("sk", || panic!("boom")));
    assert!(result.is_err());
    assert_eq!(locale::current(), "en");
}

#[laravel::test(app = create_in_scope)]
#[allow(clippy::unused_async)]
async fn b1_set_inside_using_is_undone_afterwards(app: Application) {
    let _ = &app;
    let inside = locale::using("sk", || {
        locale::set("de");
        locale::current()
    });
    assert_eq!(inside, "de");
    assert_eq!(locale::current(), "en");
}

#[laravel::test(app = create_in_scope)]
#[allow(clippy::unused_async)]
async fn scoped_names_only_the_using_locale(app: Application) {
    let _ = &app;
    locale::set("sk");
    assert_eq!(locale::scoped(), None);
    assert_eq!(locale::using("de", locale::scoped).as_deref(), Some("de"));
    let inner = locale::using("de", || {
        locale::set("en");
        locale::scoped()
    });
    assert_eq!(inner.as_deref(), Some("en"));
    assert_eq!(locale::using("../x", locale::scoped), None);
    assert_eq!(locale::scoped(), None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn b1_using_is_isolated_between_spawned_tasks() {
    let app = create_in_scope();
    let wrong = app
        .scope(async || {
            let mut handles = Vec::new();
            for tag in ["sk", "de"] {
                handles.push(laravel::task::spawn(async move {
                    let mut wrong = 0u32;
                    for _ in 0..20_000 {
                        if locale::using(tag, locale::current) != tag {
                            wrong += 1;
                        }
                        tokio::task::yield_now().await;
                    }
                    wrong
                }));
            }
            let mut total = 0;
            for handle in handles {
                total += handle.await.unwrap();
            }
            (total, locale::current())
        })
        .await;
    assert_eq!(wrong, (0, "en".to_owned()));
}

#[laravel::test(app = create_in_scope)]
async fn b1_spawned_tasks_share_the_context_locale_by_design(app: Application) {
    let _ = &app;
    laravel::task::spawn(async { locale::set("sk") }).await.unwrap();
    assert_eq!(locale::current(), "sk");
}

#[laravel::test(app = create_in_scope)]
#[allow(clippy::unused_async)]
async fn b5_set_ignores_a_malformed_locale(app: Application) {
    let _ = &app;
    for bad in [
        "../../etc/passwd",
        "",
        "sk/../en",
        "sk\0",
        " sk",
        "x".repeat(64).as_str(),
    ] {
        locale::set(bad);
        assert_eq!(locale::current(), "en", "{bad:?} was accepted");
        assert_eq!(locale::using(bad, locale::current), "en", "{bad:?} was accepted");
    }
}

#[test]
fn b8_preferred_reads_q_case_insensitively_and_clamps_it() {
    let supported = vec!["en".to_owned(), "sk".to_owned()];
    assert_eq!(
        locale::preferred("sk;Q=0.1, en;q=0.9", &supported).as_deref(),
        Some("en")
    );
    assert_eq!(
        locale::preferred("sk; q = 0.1, en;q=0.9", &supported).as_deref(),
        Some("en")
    );
    assert_eq!(locale::preferred("sk;q=5, en", &supported).as_deref(), Some("sk"));
    assert_eq!(locale::preferred("en;q=0.9, sk;q=5", &supported).as_deref(), Some("sk"));
    assert_eq!(locale::preferred("sk;q=inf, en;q=1", &supported).as_deref(), Some("sk"));
    assert_eq!(
        locale::preferred("sk;q=-1, en;q=0.1", &supported).as_deref(),
        Some("en")
    );
    assert_eq!(
        locale::preferred("sk;q=NaN, en;q=0.1", &supported).as_deref(),
        Some("en")
    );
}

#[test]
fn b8_preferred_equates_dash_and_underscore() {
    let supported = vec!["en".to_owned(), "pt_BR".to_owned()];
    assert_eq!(locale::preferred("pt-BR", &supported).as_deref(), Some("pt_BR"));
    assert_eq!(locale::preferred("PT_br", &supported).as_deref(), Some("pt_BR"));
    let supported = vec!["en-US".to_owned(), "sk".to_owned()];
    assert_eq!(locale::preferred("en_US", &supported).as_deref(), Some("en-US"));
    // A bare language never picks a regional locale (Symfony doesn't either, by design).
    let supported = vec!["sk".to_owned(), "en_US".to_owned()];
    assert_eq!(locale::preferred("en", &supported), None);
}

#[test]
fn doc12_supported_removes_every_duplicate() {
    let config = LocaleConfig {
        locale: "en".into(),
        fallback_locale: "en".into(),
        supported_locales: vec!["en".into(), "sk".into(), " en".into(), "sk".into(), "de".into()],
    };
    assert_eq!(config.supported(), vec!["en", "sk", "de"]);
}

/// Runs in a child process (see the test below), with `APP_*` set in the process environment.
#[test]
#[ignore = "run by doc4_app_locale_is_read_without_configure in a child process"]
fn doc4_child_reads_the_process_environment() {
    assert_eq!(locale::current(), "sk");
    assert_eq!(locale::fallback(), "de");
    assert_eq!(locale::config().supported(), vec!["sk", "de", "en"]);

    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create();
    let seen = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(app.scope(async || (locale::current(), locale::fallback())));
    assert_eq!(seen, ("sk".to_owned(), "de".to_owned()));
}

#[test]
fn doc4_app_locale_is_read_without_configure() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "doc4_child_reads_the_process_environment", "--ignored"])
        .env("APP_LOCALE", "sk")
        .env("APP_FALLBACK_LOCALE", "de")
        .env("APP_SUPPORTED_LOCALES", "sk,de,en")
        .output()
        .unwrap();
    assert!(
        output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn b5_is_valid_checks_the_locale_shape() {
    for good in ["en", "pt_BR", "zh-Hant-TW", "sr_Latn_RS", "fil"] {
        assert!(locale::is_valid(good), "{good}");
    }
    for bad in ["", "1en", "sk/en", "../en", "en.json", "sk\0", "sk ", &"x".repeat(36)] {
        assert!(!locale::is_valid(bad), "{bad:?}");
    }
    assert!(!locale::set("en"), "outside a context there is nowhere to keep it");
}

#[laravel::test]
#[allow(clippy::unused_async)]
async fn cr6_an_invalid_app_locale_is_never_the_current_locale() {
    let app = configure()
        .with_envs([("APP_LOCALE", "../x"), ("APP_FALLBACK_LOCALE", "../../y")])
        .create();
    let seen = app.scope(async || (locale::current(), locale::fallback())).await;
    assert_eq!(seen, ("en".to_owned(), "en".to_owned()));

    let app = configure()
        .with_envs([("APP_LOCALE", "../x"), ("APP_FALLBACK_LOCALE", "sk")])
        .create();
    assert_eq!(app.scope(async || locale::current()).await, "sk");
}

#[laravel::test(app = create)]
#[allow(clippy::unused_async)]
async fn cr6_an_invalid_hidden_locale_is_skipped(app: Application) {
    let _ = &app;
    laravel::context::add_hidden("roundly.locale", "../../x");
    assert_eq!(locale::current(), "en");
}
