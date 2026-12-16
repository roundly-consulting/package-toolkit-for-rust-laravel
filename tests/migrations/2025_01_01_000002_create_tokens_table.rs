use laravel::db::AnyTransaction;

/// ULID keys, as PHP's `HasUlids` + `$table->ulid('id')->primary()` creates them.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tokens", |table| {
            table.ulid("id").primary();
            table.ulid("owner_id").nullable();
            table.string("name");
        })
        .await
}
