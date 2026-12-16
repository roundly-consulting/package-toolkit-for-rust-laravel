//! Q25: a host model's `SoftDeletable` hook hides a trashed row where PHP's `SoftDeletes` global
//! scope would (campaigns B6: a trashed user still resolved as a recipient).

#![cfg(feature = "database")]

mod common;

use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::database::{
    SoftDeletable, is_trashed, not_trashed, query, query_without_trashed, without_trashed,
};

#[model(table = "members")]
struct Member {
    id: i64,
    name: String,
    deleted_at: Option<Timestamp>,
}

impl SoftDeletable for Member {
    const DELETED_AT: Option<&'static str> = Some("deleted_at");
}

/// The same table, read by a host that doesn't soft-delete it.
#[model(table = "members")]
struct Plain {
    id: i64,
    name: String,
    deleted_at: Option<Timestamp>,
}

impl SoftDeletable for Plain {}

/// Soft-deleted, but the model doesn't map the column.
#[model(table = "members")]
struct Unmapped {
    id: i64,
    name: String,
}

impl SoftDeletable for Unmapped {
    const DELETED_AT: Option<&'static str> = Some("deleted_at");
}

/// Resolves a host model by key the way a twin does: generic over the host model.
async fn resolve<M>(id: i64) -> laravel::Result<Option<M>>
where
    M: SoftDeletable + laravel::model::Model<Key = i64>,
{
    query_without_trashed::<M>().filter(M::META.key.eq(id)).first().await
}

#[laravel::test(app = common::create)]
async fn a_trashed_host_model_is_hidden(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let live = create!(Member { name: "Ada" }).await?;
    let trashed = create!(Member {
        name: "Bob",
        deleted_at: Some(laravel::now().timestamp())
    })
    .await?;

    // The unscoped query (all Laravel Rust has) still returns the trashed row: B6.
    assert_eq!(query::<Member>().count().await?, 2);

    assert!(resolve::<Member>(live.id).await?.is_some());
    assert!(resolve::<Member>(trashed.id).await?.is_none());
    assert_eq!(query_without_trashed::<Member>().count().await?, 1);
    assert_eq!(without_trashed(query::<Member>()).count().await?, 1);
    assert!(!is_trashed(&live));
    assert!(is_trashed(&trashed));
    assert!(not_trashed::<Member>().is_some());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_model_without_soft_deletes_keeps_every_row(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let trashed = create!(Member {
        name: "Bob",
        deleted_at: Some(laravel::now().timestamp())
    })
    .await?;

    let plain = resolve::<Plain>(trashed.id).await?;
    assert!(plain.is_some());
    assert!(plain.as_ref().is_some_and(|plain| !is_trashed(plain)));
    assert!(not_trashed::<Plain>().is_none());
    assert_eq!(query_without_trashed::<Plain>().count().await?, 1);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_scope_needs_no_mapped_field_but_is_trashed_does(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let trashed = create!(Member {
        name: "Bob",
        deleted_at: Some(laravel::now().timestamp())
    })
    .await?;

    assert!(resolve::<Unmapped>(trashed.id).await?.is_none());
    let unscoped = query::<Unmapped>().first().await?;
    assert!(unscoped.as_ref().is_some_and(|row| !is_trashed(row)));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_condition_is_qualified_for_joins(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let live = create!(Member { name: "Ada" }).await?;
    // A self-join: an unqualified `deleted_at` would be ambiguous.
    let joined = query_without_trashed::<Member>()
        .join(
            laravel::db::Source::from("members as other"),
            laravel::db::col("other.id").eq(laravel::db::col("members.id")),
        )
        .count()
        .await?;
    assert_eq!(joined, 1);
    assert!(resolve::<Member>(live.id).await?.is_some());
    Ok(())
}
