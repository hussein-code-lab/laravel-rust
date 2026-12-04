use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bookings", |table| {
            table.id();
            table.string("booking_reference").unique();
            table.foreign_id("resort_id").constrained().restrict_on_delete();
            table.string("customer_name");
            table.string("customer_phone");
            table.date("check_in_date");
            table.integer("days_count");
            table.date("check_out_date");
            table.decimal("total_rent_amount", 10, 2);
            table
                .enumeration(
                    "status",
                    ["pending", "confirmed", "checked_in", "completed", "cancelled"],
                )
                .default("pending");
            table.text("notes").nullable();
            table.timestamps();

            table.index(["resort_id", "status", "check_in_date", "check_out_date"]);
            table.check("bookings_days_count_check", col("days_count").ge(1));
            table.check(
                "bookings_dates_check",
                col("check_out_date").gt(col("check_in_date")),
            );
            table.check(
                "bookings_total_rent_amount_check",
                col("total_rent_amount").ge(0),
            );
        })
        .await
}
