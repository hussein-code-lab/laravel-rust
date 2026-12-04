use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("resorts", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.text("description");
            table.decimal("price_per_day", 10, 2);
            table.string("map_url");
            table.string("whatsapp_number");
            table.string("snapchat_url").nullable();
            table.string("tiktok_url").nullable();
            table.json("features").default("[]");
            table.json("images").default("[]");
            table.boolean("is_active").default(true);
            table.timestamps();

            table.check("resorts_price_per_day_check", col("price_per_day").ge(0));
        })
        .await
}
