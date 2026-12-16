//! The test application for the database helpers: SQLite in memory, or the engine named by
//! `DB_CONNECTION` / `DATABASE_URL` (the CI's PostgreSQL and MySQL legs).

#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

laravel::db::migrations!(pub fn fixture_migrations = "tests/migrations");

/// The engine the suite runs on: `sqlite`, `pgsql` or `mysql`.
pub fn engine() -> String {
    std::env::var("DB_CONNECTION").unwrap_or_else(|_| "sqlite".to_owned())
}

pub fn on_sqlite() -> bool {
    engine() == "sqlite"
}

fn database() -> [(String, String); 2] {
    [
        ("DB_CONNECTION".to_owned(), engine()),
        (
            "DATABASE_URL".to_owned(),
            std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".to_owned()),
        ),
    ]
}

/// The application, each test in its own migrated database copy.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(database())
        .with_migrations(fixture_migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}

/// The application without the per-test transaction, so several connections see each other's
/// commits (the lock tests). Its tables are made by the test itself.
pub fn create_committing() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(database())
        .create()
}
