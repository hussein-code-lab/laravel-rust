use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_payments", |table| {
            table.id();
            table.string("receipt_number").unique();
            table.foreign_id("booking_id").constrained().cascade_on_delete();
            table.enumeration(
                "payment_stage",
                ["booking_deposit", "security_deposit", "remaining_rent"],
            );
            table.decimal("amount", 10, 2);
            table.enumeration("payment_method", ["payment_link", "bank_transfer", "cash"]);
            table.timestamp("paid_at");
            table.string("notes").nullable();
            table.timestamps();

            table.index(["booking_id", "payment_stage"]);
            table.index(["paid_at", "payment_stage"]);
            table.check("booking_payments_amount_check", col("amount").gt(0));
        })
        .await
}
