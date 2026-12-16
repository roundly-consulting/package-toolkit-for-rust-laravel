use laravel::db::AnyTransaction;

/// A counter the lock tests increment with a read-then-write.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tallies", |table| {
            table.string("name").primary();
            table.big_integer("total");
        })
        .await
}
