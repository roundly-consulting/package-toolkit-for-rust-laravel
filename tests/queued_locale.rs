//! A8: the request's locale travels into the jobs it dispatches. Laravel Rust copies hidden
//! context values into a job's payload by design, and the toolkit keeps that behaviour.

use std::sync::Mutex;

use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale;

static SEEN: Mutex<Option<String>> = Mutex::new(None);

/// Records the locale it runs in.
#[derive(Queueable)]
pub struct RecordLocale;

#[job]
impl RecordLocale {
    async fn handle(self) -> laravel::Result<()> {
        tokio::task::yield_now().await;
        *SEEN.lock().unwrap() = Some(locale::current());
        Ok(())
    }
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_LOCALE", "en"), ("APP_FALLBACK_LOCALE", "en")])
        .with_config(package_toolkit_for_rust_laravel::configure)
        .create()
}

#[laravel::test(app = create)]
async fn a8_the_locale_travels_into_queued_jobs(app: Application) {
    let _ = &app;
    locale::set("sk");
    RecordLocale.dispatch().await.unwrap();
    assert_eq!(SEEN.lock().unwrap().as_deref(), Some("sk"));
}
