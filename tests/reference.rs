//! Tests for host-model references and the database helpers.

#![cfg(feature = "database")]

use std::sync::Arc;

use laravel::config::database::ConnectionConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::async_trait;
use package_toolkit_for_rust_laravel::database::{morph_name, query, query_on_read_connection, read_connection};
use package_toolkit_for_rust_laravel::reference::{self, DefaultReference, ModelRef, RefKey, RenderReference};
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

#[laravel::test(app = create)]
async fn the_default_renderer_sends_class_basenames_only(app: Application) -> laravel::Result<()> {
    let _ = &app;
    // A PHP twin in a host without a morph map stores the class name in `*_type`.
    let rendered = reference::render(
        "comments.author",
        &[ModelRef::new("App\\Models\\User", 7), ModelRef::new("post", 1)],
    )
    .await?;
    assert_eq!(
        rendered,
        vec![json!({"id": 7, "type": "User"}), json!({"id": 1, "type": "post"})]
    );
    testing_for_rust_laravel::json::assert_no_class_names(&Value::Array(rendered));
    Ok(())
}

#[test]
fn class_basename_matches_php() {
    // Pinned against PHP's `class_basename` (`basename(str_replace('\\', '/', $class))`).
    for (kind, expected) in [
        ("App\\Models\\User", "User"),
        ("post", "post"),
        ("App/Models/User", "User"),
        ("App\\Models\\", "Models"),
        ("a/b//", "b"),
        ("\\", ""),
        ("/", ""),
        ("", ""),
        ("Foo\\Bar/Baz", "Baz"),
        ("a\\b\\c.d", "c.d"),
    ] {
        assert_eq!(reference::class_basename(kind), expected, "{kind:?}");
    }
}

#[laravel::test(app = create_with_renderer)]
async fn the_application_swaps_the_renderer(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let rendered = reference::render_one("comments.author", &ModelRef::new("user", 7)).await?;
    assert_eq!(rendered, json!({"id": 7, "type": "user", "role": "comments.author"}));
    Ok(())
}

#[model(table = "pages")]
struct Slugged {
    id: String,
    title: String,
}

#[laravel::test(app = create)]
async fn doc3_references_with_string_and_uuid_keys_render(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let uuid = laravel::str::Uuid::nil();
    let references = [
        ModelRef::new("user", 7),
        ModelRef::new("team", "acme"),
        ModelRef::new("invoice", uuid),
        ModelRef::new("order", package_toolkit_for_rust_laravel::ulid::nil()),
    ];
    let rendered = reference::render("comments.author", &references).await?;
    assert_eq!(
        rendered,
        vec![
            json!({"id": 7, "type": "user"}),
            json!({"id": "acme", "type": "team"}),
            json!({"id": "00000000-0000-0000-0000-000000000000", "type": "invoice"}),
            json!({"id": "00000000000000000000000000", "type": "order"}),
        ]
    );
    assert_eq!(
        serde_json::to_value(&references[1])?,
        json!({"type": "team", "id": "acme"})
    );
    assert_eq!(references[0].id.to_string(), "7");
    assert_eq!(references[1].id.to_string(), "acme");
    assert_eq!(ModelRef::new("team", "acme".to_owned()), references[1]);
    assert_eq!(ModelRef::new("team", 7u32).id, RefKey::Int(7));
    let back: ModelRef = serde_json::from_value(json!({"type": "user", "id": 7}))?;
    assert_eq!(back, references[0]);
    let back: ModelRef = serde_json::from_value(json!({"type": "team", "id": "acme"}))?;
    assert_eq!(back, references[1]);

    let row = create!(Slugged {
        id: "intro",
        title: "Hello"
    })
    .await?;
    assert_eq!(ModelRef::of(&row), ModelRef::new("slugged", "intro"));
    assert_eq!(
        reference::render_one("x", &ModelRef::of(&row)).await?,
        json!({"id": "intro", "type": "slugged"})
    );
    Ok(())
}

/// A second, migrated in-memory database (`second`).
async fn second_connection(app: &Application) {
    laravel::db::manager().add_connection("second", ConnectionConfig::new("sqlite::memory:"));
    app.command("migrate --database=second --force")
        .await
        .assert_successful();
}

#[laravel::test(app = create)]
async fn a_model_queries_the_connection_it_was_read_from(app: Application) -> laravel::Result<()> {
    second_connection(&app).await;
    let local = create!(Article { title: "Default" }).await?;
    laravel::db::using_connection("second", async { create!(Article { title: "Second" }).await }).await?;
    let remote = Article::query()
        .connection("second")
        .first()
        .await?
        .unwrap_or_else(|| panic!("no row on `second`"));

    let default = laravel::db::manager().default_connection_name();
    assert_eq!(read_connection(&local), Some(default.as_str()));
    assert_eq!(read_connection(&remote), Some("second"));
    // Built in memory, as a fake or a cache would.
    let unsaved = Article {
        id: local.id,
        title: "Cached".to_owned(),
        __connection: laravel::model::__Connection::default(),
    };
    assert_eq!(read_connection(&unsaved), None);

    let titles = |rows: Vec<Article>| rows.into_iter().map(|row| row.title).collect::<Vec<_>>();
    assert_eq!(titles(query_on_read_connection(&remote).get().await?), ["Second"]);
    assert_eq!(titles(query_on_read_connection(&local).get().await?), ["Default"]);
    assert_eq!(titles(query_on_read_connection(&unsaved).get().await?), ["Default"]);
    Ok(())
}

#[model(table = "articles")]
struct WideArticle {
    id: u64,
    title: String,
}

#[laravel::test(app = create)]
async fn cr1_a_u64_keyed_model_has_a_reference(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let row = create!(WideArticle { title: "Wide" }).await?;
    assert_eq!(ModelRef::of(&row), ModelRef::new("wide_article", row.id));
    assert_eq!(ModelRef::of(&row).id, RefKey::Int(i64::try_from(row.id).unwrap_or(-1)));
    Ok(())
}

fn create_with_failing_renderer() -> Application {
    configure()
        .with_services(|app| {
            app.singleton_as::<dyn RenderReference, _, _>(|_| async {
                Err(laravel::Error::msg("the renderer needs the database, which is down"))
            });
        })
        .create()
}

#[laravel::test(app = create_with_failing_renderer)]
async fn cr3_a_failing_renderer_factory_is_reported_not_replaced(app: Application) {
    let _ = &app;
    let error = reference::render("comments.author", &[ModelRef::new("user", 7)])
        .await
        .expect_err("the factory error must come back");
    assert!(error.to_string().contains("which is down"), "{error}");
    assert!(
        reference::render_one("comments.author", &ModelRef::new("user", 7))
            .await
            .is_err()
    );
}

struct Miscounted(usize);

#[async_trait]
impl RenderReference for Miscounted {
    async fn render(&self, _role: &str, _references: &[ModelRef]) -> laravel::Result<Vec<Value>> {
        Ok(vec![json!({"id": 1}); self.0])
    }
}

fn create_with(count: usize) -> Application {
    configure()
        .with_services(move |app| {
            app.instance_as(Arc::new(Miscounted(count)) as Arc<dyn RenderReference>);
        })
        .create()
}

fn create_with_none() -> Application {
    create_with(0)
}

fn create_with_two() -> Application {
    create_with(2)
}

#[laravel::test(app = create_with_none)]
async fn cr4_a_renderer_returning_too_few_values_is_an_error(app: Application) {
    let _ = &app;
    let refs = [ModelRef::new("user", 1), ModelRef::new("user", 2)];
    let error = reference::render("x", &refs).await.expect_err("too few values");
    assert_eq!(error.status(), 500);
    assert!(reference::render_one("x", &refs[0]).await.is_err());
}

#[laravel::test(app = create_with_two)]
async fn cr4_a_renderer_returning_too_many_values_is_an_error(app: Application) {
    let _ = &app;
    let refs = [ModelRef::new("user", 1)];
    assert!(reference::render("x", &refs).await.is_err());
    assert!(reference::render_one("x", &refs[0]).await.is_err());
    let three = [
        ModelRef::new("user", 1),
        ModelRef::new("user", 2),
        ModelRef::new("user", 3),
    ];
    assert!(reference::render("x", &three).await.is_err());
}
