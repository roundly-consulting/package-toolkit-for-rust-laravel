//! Transactions that hold a lock on a `(type, id)` pair, for a model the crate can't lock by row.
//!
//! PHP locks a host row with `lockForUpdate()` on its class. A Rust crate that only holds a
//! [`ModelRef`] (a morph name and a key) can't name the host table, so it locks the pair instead:
//! [`transaction`] runs a callback in a transaction that holds an advisory lock on the reference,
//! and a second caller for the same reference waits until the first one commits or rolls back.
//!
//! | Database | Lock |
//! |---|---|
//! | PostgreSQL | `pg_advisory_xact_lock(key)`, released by the commit or rollback |
//! | MySQL, MariaDB | `GET_LOCK(name, 50)` on a session of its own, released after the transaction ends |
//! | SQLite | none: the transaction begins `IMMEDIATE` (Laravel Rust 0.4), taking SQLite's one write lock up front |
//!
//! ```ignore
//! use package_toolkit_for_rust_laravel::lock;
//!
//! let report = lock::transaction(&subject, async |_tx| {
//!     // No other filing about `subject` runs until this one commits.
//!     refuse_duplicates(&subject).await?;
//!     store(&subject).await
//! })
//! .await?;
//! ```
//!
//! Open the transaction here, not inside another one: nested in an open transaction, the callback
//! runs in a savepoint, and MySQL's lock ends with the callback instead of the outer commit.
//! PostgreSQL's lock lasts until the outer transaction ends either way.

use laravel::db::{Connection, Driver, Transaction};

use crate::reference::{ModelRef, RefKey};

/// How long MySQL waits for the lock, in seconds: `InnoDB`'s default `innodb_lock_wait_timeout`.
const MYSQL_WAIT_SECONDS: i64 = 50;

/// The lock on a reference wasn't granted in time (MySQL's `GET_LOCK` timed out). It turns into
/// a `503`: the caller may try again.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("The lock on [{reference}] was not granted in time.")]
pub struct LockNotGranted {
    reference: String,
}

impl LockNotGranted {
    /// The locked reference, as `type:id`.
    pub fn reference(&self) -> &str {
        &self.reference
    }
}

/// The 64-bit lock key of `reference`: FNV-1a of its morph name and canonical key (`5` and `"5"`
/// give the same key). Stable across builds and platforms. Two references may share a key; they
/// then only wait for each other.
pub fn key(reference: &ModelRef) -> i64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET;
    for byte in reference
        .kind
        .bytes()
        .chain(std::iter::once(0))
        .chain(canonical_key(&reference.id).bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    i64::from_ne_bytes(hash.to_ne_bytes())
}

/// The MySQL lock name of `reference` (`GET_LOCK` takes at most 64 characters): `rtk:` and the
/// [`key`] in hex.
pub fn name(reference: &ModelRef) -> String {
    format!("rtk:{:016x}", key(reference))
}

/// The key as text, with a canonical integer string written as the integer.
fn canonical_key(key: &RefKey) -> String {
    match key.as_int() {
        Some(id) => id.to_string(),
        None => match key {
            RefKey::Int(id) => id.to_string(),
            RefKey::String(text) => text.clone(),
        },
    }
}

/// Runs `callback` in a transaction on the default connection that holds the lock on `reference`,
/// returning the callback's value. The transaction commits when the callback returns `Ok` and rolls
/// back when it returns an error, like `laravel::db::transaction`.
///
/// # Errors
///
/// [`NoApplication`](crate::app::NoApplication) outside a running application; [`LockNotGranted`]
/// (503) when MySQL's lock wait times out; otherwise the callback's error or the transaction's own.
pub async fn transaction<T, F>(reference: &ModelRef, callback: F) -> laravel::Result<T>
where
    F: AsyncFnOnce(&mut Transaction<'_>) -> laravel::Result<T>,
{
    crate::app::ensure_running("lock::transaction()")?;
    transaction_on(&laravel::db::default_connection()?, reference, callback).await
}

/// [`transaction`] on `connection`.
///
/// # Errors
///
/// As [`transaction`].
pub async fn transaction_on<T, F>(connection: &Connection, reference: &ModelRef, callback: F) -> laravel::Result<T>
where
    F: AsyncFnOnce(&mut Transaction<'_>) -> laravel::Result<T>,
{
    match connection.driver() {
        Driver::Postgres => {
            let key = key(reference);
            connection
                .transaction(async move |tx| {
                    tx.query("SELECT pg_advisory_xact_lock($1)::text")
                        .bind(key)
                        .statement()
                        .await?;
                    callback(tx).await
                })
                .await
        }
        Driver::MySql | Driver::MariaDb => mysql(connection, reference, callback).await,
        Driver::Sqlite => connection.transaction(callback).await,
    }
}

/// MySQL's named locks belong to a session, not a transaction, so the lock is taken on a session
/// of its own that outlives the work's transaction, and released after the commit or rollback.
async fn mysql<T, F>(connection: &Connection, reference: &ModelRef, callback: F) -> laravel::Result<T>
where
    F: AsyncFnOnce(&mut Transaction<'_>) -> laravel::Result<T>,
{
    let name = name(reference);
    let mut holder = connection.clone().outside_transaction().begin().await?;
    let granted = holder
        .query("SELECT COALESCE(GET_LOCK(?, ?), 0)")
        .bind(name.as_str())
        .bind(MYSQL_WAIT_SECONDS)
        .scalar::<i64>()
        .await;
    match granted {
        Ok(Some(1)) => {}
        Ok(_) => {
            holder.rollback().await?;
            return Err(laravel::Error::new(
                503,
                LockNotGranted {
                    reference: format!("{}:{}", reference.kind, canonical_key(&reference.id)),
                },
            ));
        }
        Err(error) => {
            holder.rollback().await?;
            return Err(error);
        }
    }

    let held = Held {
        holder: Some(holder),
        name,
    };
    let outcome = connection.transaction(callback).await;
    let released = held.release().await;
    let value = outcome?;
    released?;
    Ok(value)
}

/// A granted MySQL lock and the session that holds it.
///
/// A caller that stops waiting (a request whose client disconnected) drops it mid-transaction.
/// The session would then go back to the pool still holding the lock, and every later caller for
/// the reference would time out, so the drop releases it in a task of its own.
struct Held {
    holder: Option<Transaction<'static>>,
    name: String,
}

impl Held {
    async fn release(mut self) -> laravel::Result<()> {
        match self.holder.take() {
            Some(holder) => release(holder, std::mem::take(&mut self.name)).await,
            None => Ok(()),
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(holder) = self.holder.take()
            && crate::app::is_running()
        {
            let name = std::mem::take(&mut self.name);
            drop(laravel::task::spawn(async move { release(holder, name).await }));
        }
    }
}

async fn release(mut holder: Transaction<'static>, name: String) -> laravel::Result<()> {
    let released = holder
        .query("SELECT RELEASE_LOCK(?)")
        .bind(name.as_str())
        .statement()
        .await;
    let ended = holder.rollback().await;
    released?;
    ended
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_stable_and_follow_the_canonical_key() {
        let post = ModelRef::new("post", 5);
        assert_eq!(key(&post), key(&ModelRef::new("post", "5")));
        assert_ne!(key(&post), key(&ModelRef::new("post", "05")));
        assert_ne!(key(&post), key(&ModelRef::new("comment", 5)));
        // `po` + `st5` must not collide with `post` + `5`: the separator keeps them apart.
        assert_ne!(key(&ModelRef::new("po", "st5")), key(&post));
        // Pinned: the key is part of the lock's contract between processes and builds.
        assert_eq!(key(&post), -32_099_315_488_427_600);
        assert_eq!(name(&post), "rtk:ff8df5d7b6c771b0");
        assert!(name(&ModelRef::new("x".repeat(500), "y".repeat(500))).len() <= 64);
    }
}
