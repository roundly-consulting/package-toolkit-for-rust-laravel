use laravel::db::Transaction;

/// A host table with PHP's `SoftDeletes` column.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("members", |table| {
            table.id();
            table.string("name");
            table.soft_deletes();
        })
        .await
}
