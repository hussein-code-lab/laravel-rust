use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("security_settlements", |table| {
            table.id();
            table
                .foreign_id("booking_id")
                .unique()
                .constrained()
                .cascade_on_delete();
            table.decimal("original_security_amount", 10, 2);
            table.decimal("deducted_amount", 10, 2).default(0);
            table.decimal("refunded_amount", 10, 2);
            table.text("deduction_reason").nullable();
            table.enumeration("refund_method", ["cash", "bank_transfer"]);
            table.timestamp("settled_at");
            table.timestamps();

            table.index(["settled_at"]);
            table.check(
                "security_settlements_amounts_check",
                col("original_security_amount").ge(0)
                    & col("deducted_amount").ge(0)
                    & col("refunded_amount").ge(0),
            );
        })
        .await
}
