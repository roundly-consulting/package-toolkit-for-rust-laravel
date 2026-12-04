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
