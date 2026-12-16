use laravel::db::Transaction;

/// A counter the lock tests increment with a read-then-write.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tallies", |table| {
            table.string("name").primary();
            table.big_integer("total");
        })
        .await
}
