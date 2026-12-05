//! Reaching the running application without panicking outside one.
//!
//! Laravel Rust's `laravel::resolve()`, `laravel::config()` and `laravel::db::manager()` panic
//! when no application runs (a plain unit test, a doctest, a background thread the host spawned
//! itself). A package's public helpers return an error there instead:
//!
//! ```ignore
//! /// The package's API, as registered in the container: the manager, or a fake in tests.
//! ///
//! /// # Errors
//! ///
//! /// [`NoApplication`](package_toolkit_for_rust_laravel::app::NoApplication) outside a running
//! /// application, or when no provider registered the API.
//! pub async fn comments() -> laravel::Result<Inject<dyn CommentsApi>> {
//!     package_toolkit_for_rust_laravel::app::resolve::<dyn CommentsApi>().await
//! }
//! ```
//!
//! A function that reads config or the database directly calls [`ensure_running`] first.

use std::any::type_name;

use laravel::container::Inject;
use laravel::context::Context;

/// Whether an application runs around this code: a request, job, command or test app.
pub fn is_running() -> bool {
    Context::current().is_some()
}

/// The error for code that needs a running application and was called outside one.
///
/// It turns into a `500` [`laravel::Error`]; find it again with `error.downcast_ref::<NoApplication>()`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{what}` needs a running Laravel Rust application (a request, job, command or test app), and there is none.")]
pub struct NoApplication {
    what: String,
}

impl NoApplication {
    /// The error for `what`, such as `comments()`.
    pub fn new(what: impl Into<String>) -> Self {
        Self { what: what.into() }
    }

    /// What needed the application.
    pub fn what(&self) -> &str {
        &self.what
    }
}

/// `Ok` inside a running application.
///
/// # Errors
///
/// [`NoApplication`] (status 500) naming `what` outside one.
pub fn ensure_running(what: &str) -> laravel::Result<()> {
    if is_running() {
        Ok(())
    } else {
        Err(laravel::Error::new(500, NoApplication::new(what)))
    }
}

/// `laravel::resolve::<T>()`, but an error instead of a panic outside a running application.
///
/// # Errors
///
/// [`NoApplication`] outside a running application; inside one, the container's own error when
/// nothing is registered as `T` or its factory fails.
pub async fn resolve<T: ?Sized + Send + Sync + 'static>() -> laravel::Result<Inject<T>> {
    ensure_running(&format!("laravel::resolve::<{}>()", type_name::<T>()))?;
    laravel::resolve::<T>().await
}
