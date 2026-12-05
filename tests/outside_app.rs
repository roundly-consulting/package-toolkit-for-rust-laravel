//! Helpers that need an application return an error outside one; they never panic.

use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::app;
use package_toolkit_for_rust_laravel::reference::{self, ModelRef, RenderReference};
use serde_json::json;

#[test]
fn no_application_runs_in_a_plain_test() {
    assert!(!app::is_running());
    let error = app::ensure_running("comments()").unwrap_err();
    assert_eq!(error.status(), 500);
    assert!(
        error
            .to_string()
            .contains("`comments()` needs a running Laravel Rust application")
    );
}

#[tokio::test]
async fn resolve_is_an_error_outside_an_application() {
    let error = app::resolve::<dyn RenderReference>()
        .await
        .err()
        .unwrap_or_else(|| panic!("resolved"));
    assert_eq!(error.status(), 500);
    assert!(
        error
            .to_string()
            .contains("dyn package_toolkit_for_rust_laravel::reference::RenderReference")
    );
    let source = error
        .downcast_ref::<app::NoApplication>()
        .unwrap_or_else(|| panic!("not NoApplication"));
    assert!(source.what().contains("RenderReference"));
}

#[tokio::test]
async fn references_render_with_the_default_renderer_outside_an_application() -> laravel::Result<()> {
    let rendered = reference::render("comments.author", &[ModelRef::new("user", 7)]).await?;
    assert_eq!(rendered, vec![json!({"id": 7, "type": "user"})]);
    assert_eq!(
        reference::render_one("comments.author", &ModelRef::new("team", "acme")).await?,
        json!({"id": "acme", "type": "team"})
    );
    Ok(())
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

#[laravel::test(app = create)]
async fn inside_an_application_resolve_reaches_the_container(app: Application) -> laravel::Result<()> {
    let _ = &app;
    assert!(app::is_running());
    app::ensure_running("comments()")?;
    let error = app::resolve::<dyn RenderReference>()
        .await
        .err()
        .unwrap_or_else(|| panic!("resolved"));
    assert!(
        error.downcast_ref::<app::NoApplication>().is_none(),
        "the container's own error: {error}"
    );
    Ok(())
}
