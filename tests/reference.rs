//! Tests for host-model references and the database helpers.

#![cfg(feature = "database")]

use std::sync::Arc;

use laravel::foundation::ApplicationBuilder;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::database::{morph_name, query};
use package_toolkit_for_rust_laravel::reference::{self, DefaultReference, ModelRef, RenderReference};
use serde_json::{Value, json};

laravel::db::migrations!(fn fixture_migrations = "tests/migrations");

#[model]
struct Article {
    id: i64,
    title: String,
}

#[model(table = "articles", morph = "story")]
struct Story {
    id: i64,
    title: String,
}

struct Titles;

#[async_trait]
impl RenderReference for Titles {
    async fn render(&self, role: &str, references: &[ModelRef]) -> laravel::Result<Vec<Value>> {
        Ok(references
            .iter()
            .map(|reference| json!({"id": reference.id, "type": reference.kind, "role": role}))
            .collect())
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")])
        .with_migrations(fixture_migrations())
        .refresh_database()
}

fn create() -> Application {
    configure().create()
}

fn create_with_renderer() -> Application {
    configure()
        .with_services(|app| {
            app.instance_as(Arc::new(Titles) as Arc<dyn RenderReference>);
        })
        .create()
}

#[laravel::test(app = create)]
async fn references_use_the_morph_name_never_a_type_path(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let article = create!(Article { title: "Hello" }).await?;
    let reference = ModelRef::of(&article);

    assert_eq!(reference, ModelRef::new("article", article.id));
    assert_eq!(
        serde_json::to_value(&reference)?,
        json!({"type": "article", "id": article.id})
    );
    assert_eq!(morph_name::<Article>(), "article");
    assert_eq!(morph_name::<Story>(), "story");

    let found = query::<Article>().get().await?;
    assert_eq!(found.len(), 1);
    Ok(())
}

#[laravel::test(app = create)]
async fn the_default_renderer_gives_id_and_type(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let rendered = reference::render("comments.author", &[ModelRef::new("user", 7)]).await?;
    assert_eq!(rendered, vec![json!({"id": 7, "type": "user"})]);
    testing_for_rust_laravel::json::assert_no_class_names(&Value::Array(rendered));

    let direct = DefaultReference.render("x", &[ModelRef::new("post", 1)]).await?;
    assert_eq!(direct, vec![json!({"id": 1, "type": "post"})]);
    Ok(())
}

#[laravel::test(app = create_with_renderer)]
async fn the_application_swaps_the_renderer(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let rendered = reference::render_one("comments.author", &ModelRef::new("user", 7)).await?;
    assert_eq!(rendered, json!({"id": 7, "type": "user", "role": "comments.author"}));
    Ok(())
}
