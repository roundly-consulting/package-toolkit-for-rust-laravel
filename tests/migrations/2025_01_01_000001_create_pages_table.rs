use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pages", |table| {
            table.string("id").primary();
            table.string("title");
        })
        .await
}
