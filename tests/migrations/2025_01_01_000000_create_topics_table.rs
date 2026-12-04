use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("topics", |table| {
            table.id();
            table.json("name");
            table.json("description").nullable();
            table.json("slug").nullable();
            table.string("code").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("tags", |table| {
            table.id();
            table.json("name");
            table.big_integer("topic_id").nullable();
        })
        .await
}
