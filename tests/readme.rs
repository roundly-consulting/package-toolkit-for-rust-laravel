//! The README's usage example, run as written (the language files live in tests/fixtures).

use laravel::config::{Config, Env, Section};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::config::{Ranged, Secret};
use package_toolkit_for_rust_laravel::{locale, reference, translation};

static LANG: laravel::embed::Embedded = laravel::embed!("tests/fixtures/readme-lang");

/// The README's configuration section.
#[derive(Clone, Section)]
pub struct CommentsConfig {
    /// Comments per page.
    #[env("COMMENTS_PER_PAGE", default = "20")]
    pub per_page: Ranged<1, 100>,
    /// The spam filter key.
    #[env("COMMENTS_AKISMET_KEY")]
    pub akismet_key: Option<Secret>,
}

struct CommentsServiceProvider;

impl ServiceProvider for CommentsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        package_toolkit_for_rust_laravel::configure(config, env);
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        translation::register("comments", &LANG);
        reference::register_default(app);
    }
}

fn configure() -> laravel::foundation::ApplicationBuilder {
    testing_for_rust_laravel::app::configure(env!("CARGO_MANIFEST_DIR"), CommentsServiceProvider)
}

fn create() -> Application {
    configure().with_envs([("COMMENTS_AKISMET_KEY", "ak_live_1")]).create()
}

#[laravel::test(app = create)]
async fn the_readme_example_works(app: Application) {
    let config = app.config().section::<CommentsConfig>().clone();
    assert_eq!(config.per_page.get(), 20);
    assert_eq!(config.akismet_key.as_ref().map(Secret::expose), Some("ak_live_1"));
    assert_eq!(format!("{:?}", config.akismet_key), "Some(Secret([redacted]))");

    let message = translation::trans_with("comments::messages.posted", &[("name", "Ada")]);
    assert_eq!(message, "Comment by Ada was posted.");

    locale::set("sk");
    let message = translation::trans_with("comments::messages.posted", &[("name", "Ada")]);
    assert_eq!(message, "Komentár od Ada bol pridaný.");

    let rendered = reference::render_one("comments.author", &reference::ModelRef::new("user", 1)).await;
    assert_eq!(rendered.ok(), Some(serde_json::json!({"id": 1, "type": "user"})));
}

#[test]
#[should_panic(expected = "COMMENTS_PER_PAGE")]
fn an_out_of_range_setting_stops_the_app() {
    let _ = configure().with_envs([("COMMENTS_PER_PAGE", "500")]).create();
}
