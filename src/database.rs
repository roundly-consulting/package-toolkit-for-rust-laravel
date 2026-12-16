//! Model helpers for packages that work with any host model: a generic query, the morph name,
//! the connection a model was read from, and [`SoftDeletable`], the host-model soft-delete hook.
//!
//! Enabled by the `database` feature.

use laravel::db::{Builder, Condition, Value, col};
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

/// A host model that may be soft-deleted, PHP's `SoftDeletes`.
///
/// Laravel Rust has no global scopes, so `query::<M>()` returns trashed rows too, where PHP's
/// `newQuery()`, `find()` and relations hide them. A crate that resolves a host model bounds it
/// with `SoftDeletable` and reads it through [`query_without_trashed`] (or [`without_trashed`] /
/// [`is_trashed`]), so a trashed host row is hidden exactly where PHP would hide it.
///
/// The host says it once per model, for every crate:
///
/// ```ignore
/// use package_toolkit_for_rust_laravel::database::SoftDeletable;
///
/// impl SoftDeletable for User {
///     const DELETED_AT: Option<&'static str> = Some("deleted_at");
/// }
///
/// impl SoftDeletable for Post {} // never soft-deleted
/// ```
pub trait SoftDeletable: Model {
    /// The column whose non-null value marks a trashed row (PHP's `DELETED_AT`, `deleted_at` by
    /// default), or `None` for a model without `SoftDeletes`. The model maps it as a field, such as
    /// `pub deleted_at: Option<Timestamp>`, for [`is_trashed`] to read it.
    const DELETED_AT: Option<&'static str> = None;
}

/// The condition that hides `M`'s trashed rows: `<table>.<DELETED_AT> is null`, qualified with the
/// table so it stays unambiguous in a join. `None` (no condition) when `M` isn't soft-deleted.
/// `filter` takes the `Option` as it is.
pub fn not_trashed<M: SoftDeletable>() -> Option<Condition> {
    M::DELETED_AT.map(|column| col(format!("{}.{column}", M::META.table)).is_null())
}

/// `query` without `M`'s trashed rows ([`not_trashed`]).
pub fn without_trashed<M: SoftDeletable>(query: Builder<M>) -> Builder<M> {
    query.filter(not_trashed::<M>())
}

/// A query of `M` that hides trashed rows, like PHP's `newQuery()` on a model with `SoftDeletes`.
/// Use it wherever a crate resolves a host model by key or lists host models.
///
/// ```ignore
/// let user = query_without_trashed::<User>().filter(User::id.eq(7)).first().await?;
/// ```
pub fn query_without_trashed<M: SoftDeletable>() -> Builder<M> {
    without_trashed(query::<M>())
}

/// Whether `model` is trashed: its `DELETED_AT` column holds a value. Always `false` for a model
/// without soft deletes, or one that doesn't map the column as a field.
pub fn is_trashed<M: SoftDeletable>(model: &M) -> bool {
    let Some(column) = M::DELETED_AT else {
        return false;
    };
    M::META
        .columns
        .iter()
        .find(|field| field.name == column)
        .is_some_and(|field| !is_null(&(field.value)(model)))
}

/// Whether a bound value is SQL NULL, for every variant a `deleted_at` field can have.
fn is_null(value: &Value<'_>) -> bool {
    matches!(
        value,
        Value::Boolean(None)
            | Value::SmallInteger(None)
            | Value::Integer(None)
            | Value::BigInteger(None)
            | Value::UnsignedInteger(None)
            | Value::Real(None)
            | Value::Double(None)
            | Value::Text(None)
            | Value::Binary(None)
            | Value::Date(None)
            | Value::Time(None)
            | Value::DateTime(None)
            | Value::Timestamp(None)
            | Value::Decimal(None)
            | Value::Json(None)
            | Value::Uuid(None)
            | Value::Ulid(None)
            | Value::Vector(None)
    )
}
