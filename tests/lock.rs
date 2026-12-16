//! Q36: `lock::transaction` serialises transactions about one `(type, id)` pair. The engine tests
//! run on the CI's PostgreSQL and MySQL legs; SQLite (one writer at a time) takes no lock.

#![cfg(feature = "database")]

mod common;

use std::time::Duration;

use laravel::db;
use laravel::db::sqlx::AssertSqlSafe;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::lock;
use package_toolkit_for_rust_laravel::reference::ModelRef;
use package_toolkit_for_rust_laravel::ulid::LowerUlid;

#[laravel::test(app = common::create)]
async fn the_callback_commits_or_rolls_back(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let post = ModelRef::new("post", 5);

    let value = lock::transaction(&post, async |tx| {
        db::query!(tx, "INSERT INTO tallies (name, total) VALUES ('kept', 1)")
            .insert()
            .await?;
        Ok(7)
    })
    .await?;
    assert_eq!(value, 7);

    let failed: laravel::Result<()> = lock::transaction(&post, async |tx| {
        db::query!(tx, "INSERT INTO tallies (name, total) VALUES ('dropped', 1)")
            .insert()
            .await?;
        Err(laravel::Error::msg("refused"))
    })
    .await;
    assert!(failed.is_err());

    let names: Vec<String> = db::query!("SELECT name FROM tallies ORDER BY name")
        .select()
        .await?
        .iter()
        .map(|row| row.try_get("name"))
        .collect::<laravel::Result<_>>()?;
    assert_eq!(names, ["kept"]);
    Ok(())
}

#[tokio::test]
async fn it_needs_a_running_application() {
    let error = lock::transaction(&ModelRef::new("post", 5), async |_tx| Ok(()))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("lock::transaction()"), "{error}");
}

/// A read-then-write counter that loses updates unless the writers are serialised.
async fn bump(table: &str, row: &str, reference: &ModelRef) -> laravel::Result<()> {
    let read = format!("SELECT total FROM {table} WHERE name = ?");
    let write = format!("UPDATE {table} SET total = ? WHERE name = ?");
    let (read, write) = if common::engine() == "pgsql" {
        (
            read.replace('?', "$1"),
            write.replacen('?', "$1", 1).replacen('?', "$2", 1),
        )
    } else {
        (read, write)
    };
    lock::transaction(reference, async move |tx| {
        let total: i64 = tx
            .query(AssertSqlSafe(read.clone()))
            .bind(row)
            .scalar()
            .await?
            .unwrap_or_default();
        tokio::time::sleep(Duration::from_millis(150)).await;
        tx.query(AssertSqlSafe(write.clone()))
            .bind(total + 1)
            .bind(row)
            .update()
            .await?;
        Ok(())
    })
    .await
}

#[laravel::test(app = common::create_committing)]
async fn concurrent_transactions_on_one_reference_take_turns(app: Application) -> laravel::Result<()> {
    let _ = &app;
    if common::on_sqlite() {
        return Ok(());
    }
    let table = "lock_tallies";
    db::default_connection()?
        .query(AssertSqlSafe(format!(
            "CREATE TABLE IF NOT EXISTS {table} (name VARCHAR(64) PRIMARY KEY, total BIGINT NOT NULL)"
        )))
        .statement()
        .await?;
    let row = LowerUlid::generate().to_string();
    db::default_connection()?
        .query(AssertSqlSafe(format!(
            "INSERT INTO {table} (name, total) VALUES ('{row}', 0)"
        )))
        .insert()
        .await?;

    let reference = ModelRef::new("post", row.clone());
    let writers: Vec<_> = (0..4)
        .map(|_| {
            let (row, reference) = (row.clone(), reference.clone());
            laravel::task::spawn(async move { bump(table, &row, &reference).await })
        })
        .collect();
    for writer in writers {
        writer.await.map_err(|error| laravel::Error::msg(error.to_string()))??;
    }

    let total: Option<i64> = db::default_connection()?
        .query(AssertSqlSafe(format!("SELECT total FROM {table} WHERE name = '{row}'")))
        .scalar()
        .await?;
    assert_eq!(
        total,
        Some(4),
        "a writer lost an update: the lock didn't serialise them"
    );
    Ok(())
}

#[laravel::test(app = common::create_committing)]
async fn the_lock_is_held_until_the_transaction_ends(app: Application) -> laravel::Result<()> {
    let _ = &app;
    if common::on_sqlite() {
        return Ok(());
    }
    let reference = ModelRef::new("post", LowerUlid::generate().to_string());
    let (key, name) = (lock::key(&reference), lock::name(&reference));
    let mysql = common::engine() == "mysql";

    let free = async || -> laravel::Result<bool> {
        let other = db::default_connection()?.outside_transaction();
        if mysql {
            let free: Option<i64> = other
                .query("SELECT IS_FREE_LOCK(?)")
                .bind(name.as_str())
                .scalar()
                .await?;
            Ok(free == Some(1))
        } else {
            other
                .transaction(async |tx| {
                    let got: Option<bool> = tx
                        .query("SELECT pg_try_advisory_xact_lock($1)")
                        .bind(key)
                        .scalar()
                        .await?;
                    Ok(got == Some(true))
                })
                .await
        }
    };

    assert!(free().await?);
    let inside = lock::transaction(&reference, async |tx| {
        // The work runs in a root transaction of its own, not nested in the lock's session.
        assert_eq!(tx.level(), 1);
        free().await
    })
    .await?;
    assert!(!inside, "another session could take the lock while it was held");
    assert!(free().await?, "the lock outlived its transaction");

    // A failed callback releases it too.
    let failed: laravel::Result<()> =
        lock::transaction(&reference, async |_tx| Err(laravel::Error::msg("refused"))).await;
    assert!(failed.is_err());
    assert!(free().await?, "the lock outlived its rolled-back transaction");
    Ok(())
}

#[laravel::test(app = common::create_committing)]
async fn a_caller_that_stops_waiting_leaves_no_lock_behind(app: Application) -> laravel::Result<()> {
    let _ = &app;
    if common::on_sqlite() {
        return Ok(());
    }
    let reference = ModelRef::new("post", LowerUlid::generate().to_string());

    // The caller gives up while the work runs (a client disconnects), dropping the transaction.
    let abandoned = tokio::time::timeout(
        Duration::from_millis(200),
        lock::transaction(&reference, async |_tx| {
            tokio::time::sleep(Duration::from_secs(30)).await;
            Ok(())
        }),
    )
    .await;
    assert!(abandoned.is_err());

    // The next caller gets the lock at once, not after MySQL's 50-second wait.
    let next = tokio::time::timeout(Duration::from_secs(5), lock::transaction(&reference, async |_tx| Ok(7))).await;
    assert_eq!(next.map_err(|_| laravel::Error::msg("the lock was left held"))??, 7);
    Ok(())
}
