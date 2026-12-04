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
