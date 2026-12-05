//! Model helpers for packages that work with any host model.
//!
//! Enabled by the `database` feature.

use laravel::db::Builder;
use laravel::model::Model;

/// A query builder for any model type, for code generic over host models.
///
/// The generated `M::query()` is an inherent method, so generic code can't call it. This wraps
/// the framework function it calls, which is hidden from the framework's docs; keeping the one
/// call here means a framework change is fixed once, in the toolkit.
pub fn query<M: Model>() -> Builder<M> {
    laravel::model::__query::<M>()
}

/// The morph name a model is stored under: `#[model(morph = "..")]`, or its snake-case name.
pub fn morph_name<M: Model>() -> &'static str {
    M::META.morph
}

/// The name of the connection `model` was read from (or created on), such as `"sqlite"` or a
/// named registry connection.
///
/// `None` for a model that was built in memory or deserialized (from a cache or a job payload):
/// its writes go to the default connection, or to its `#[model(connection = "..")]`.
/// This wraps the framework method that holds the name, which is hidden from the framework's
/// docs, like [`query`].
pub fn read_connection<M: Model>(model: &M) -> Option<&str> {
    model.__connection().name()
}

/// A query of `M` on the connection `model` was read from, where `update!` on `model` writes, so
/// a re-read or a claim sees the same database.
pub fn query_on_read_connection<M: Model>(model: &M) -> Builder<M> {
    match read_connection(model) {
        Some(name) => query::<M>().connection(name),
        None => query::<M>(),
    }
}
