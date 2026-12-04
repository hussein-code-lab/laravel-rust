use app::models::{Booking, BookingStatus, Resort, User};
use app::seeders;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn admin_api_endpoints_reject_unauthenticated_and_non_admin_users(app: Application) -> laravel::Result<()> {
    let booking = Booking::factory().create().await?;
    let resort = Resort::factory().create().await?;
    let regular_user = User::factory().create().await?;

    // Unauthenticated API requests must return 401 Unauthorized
    app.get("/api/admin/bookings").await.assert_unauthorized();
    app.post(format!("/api/admin/bookings/{}/confirm", booking.id))
        .await
        .assert_unauthorized();
    app.post(format!("/api/admin/bookings/{}/payments", booking.id))
        .json(json!({
            "payment_stage": "booking_deposit",
            "amount": "500.00",
            "payment_method": "cash"
        }))
        .await
        .assert_unauthorized();
    app.get("/api/admin/reports/financials?from=2026-01-01&to=2026-12-31")
        .await
        .assert_unauthorized();
    app.get("/api/admin/resorts").await.assert_unauthorized();
    app.patch(format!("/api/admin/resorts/{}", resort.id))
        .json(json!({ "price_per_day": "2500.00" }))
        .await
        .assert_unauthorized();

    // Authenticated non-admin users must return 403 Forbidden
    app.get("/api/admin/bookings")
        .acting_as(&regular_user)
        .await
        .assert_forbidden();
    app.get("/api/admin/resorts")
        .acting_as(&regular_user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn booking_deposit_confirms_pending_booking_and_blocks_competing_pending_booking(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let resort = create!(Resort::factory() {
        price_per_day: Decimal::from(1500),
    })
    .await?;

    let check_in = laravel::time::today().plus(12.days());
    let check_out = check_in.plus(2.days());

    let booking_a = create!(Booking::factory() {
        resort: &resort,
        check_in_date: check_in,
        days_count: 2_i32,
        check_out_date: check_out,
        total_rent_amount: Decimal::from(3000),
        status: BookingStatus::Pending,
    })
    .await?;

    let booking_b = create!(Booking::factory() {
        resort: &resort,
        check_in_date: check_in,
        days_count: 2_i32,
        check_out_date: check_out,
        total_rent_amount: Decimal::from(3000),
        status: BookingStatus::Pending,
    })
    .await?;

    // Recording booking_deposit on booking A atomically transitions it to confirmed
    app.post(format!("/api/admin/bookings/{}/payments", booking_a.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "booking_deposit",
            "amount": "1000.00",
            "payment_method": "bank_transfer",
            "notes": "عربون تأكيد الحجز"
        }))
        .await
        .assert_created()
        .assert_json_path("booking.status", "confirmed")
        .assert_json_path("ledger.total_rent_paid", "1000.00")
        .assert_json_path("ledger.remaining_rent_due", "2000.00")
        .assert_json_path("ledger.security_deposit_held", "0.00");

    // Trying to confirm competing booking B for the same dates must fail with 409 Conflict
    app.post(format!("/api/admin/bookings/{}/confirm", booking_b.id))
        .acting_as(&admin)
        .await
        .assert_status(StatusCode::CONFLICT);

    // Trying to confirm booking B via booking_deposit payment must also fail with 409 Conflict
    app.post(format!("/api/admin/bookings/{}/payments", booking_b.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "booking_deposit",
            "amount": "500.00",
            "payment_method": "cash"
        }))
        .await
        .assert_status(StatusCode::CONFLICT);

    let booking_b = Booking::find_or_fail(booking_b.id).await?;
    assert_eq!(booking_b.status, BookingStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn complete_three_stage_lifecycle_settlement_and_financial_summary(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let resort = create!(Resort::factory() {
        price_per_day: Decimal::from(2000),
    })
    .await?;

    let check_in_1 = laravel::time::today().plus(2.days());
    let booking_1 = create!(Booking::factory() {
        resort: &resort,
        customer_name: "أحمد السديري",
        check_in_date: check_in_1,
        days_count: 2_i32,
        check_out_date: check_in_1.plus(2.days()),
        total_rent_amount: Decimal::from(4000),
        status: BookingStatus::Pending,
    })
    .await?;

    // Explicit admin confirmation works on pending booking
    app.post(format!("/api/admin/bookings/{}/confirm", booking_1.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("booking.status", "confirmed");

    // Stage 1: Booking deposit (1000 SAR)
    app.post(format!("/api/admin/bookings/{}/payments", booking_1.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "booking_deposit",
            "amount": "1000.00",
            "payment_method": "payment_link"
        }))
        .await
        .assert_created();

    // Stage 2: Security deposit (1500 SAR) - custody, NOT revenue
    app.post(format!("/api/admin/bookings/{}/payments", booking_1.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "security_deposit",
            "amount": "1500.00",
            "payment_method": "cash"
        }))
        .await
        .assert_created();

    // Stage 3: Remaining rent (3000 SAR)
    app.post(format!("/api/admin/bookings/{}/payments", booking_1.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "remaining_rent",
            "amount": "3000.00",
            "payment_method": "bank_transfer"
        }))
        .await
        .assert_created()
        .assert_json_path("ledger.remaining_rent_due", "0.00")
        .assert_json_path("ledger.security_deposit_held", "1500.00");

    // Overpayment of rent must fail with 422
    app.post(format!("/api/admin/bookings/{}/payments", booking_1.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "remaining_rent",
            "amount": "100.00",
            "payment_method": "cash"
        }))
        .await
        .assert_unprocessable();

    // Create second active booking with held security custody (1000 SAR) that stays unsettled
    let check_in_2 = laravel::time::today().plus(10.days());
    let booking_2 = create!(Booking::factory().confirmed() {
        resort: &resort,
        check_in_date: check_in_2,
        days_count: 1_i32,
        check_out_date: check_in_2.plus(1.day()),
        total_rent_amount: Decimal::from(2000),
    })
    .await?;

    app.post(format!("/api/admin/bookings/{}/payments", booking_2.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "booking_deposit",
            "amount": "500.00",
            "payment_method": "bank_transfer"
        }))
        .await
        .assert_created();

    app.post(format!("/api/admin/bookings/{}/payments", booking_2.id))
        .acting_as(&admin)
        .json(json!({
            "payment_stage": "security_deposit",
            "amount": "1000.00",
            "payment_method": "cash"
        }))
        .await
        .assert_created();

    // Settlement mismatch (200 + 1200 != 1500) must fail with 422
    app.post(format!("/api/admin/bookings/{}/settle-security", booking_1.id))
        .acting_as(&admin)
        .json(json!({
            "deducted_amount": "200.00",
            "refunded_amount": "1200.00",
            "deduction_reason": "كسر زجاج",
            "refund_method": "cash"
        }))
        .await
        .assert_unprocessable();

    // Deduction > 0 without reason must fail with 422
    app.post(format!("/api/admin/bookings/{}/settle-security", booking_1.id))
        .acting_as(&admin)
        .json(json!({
            "deducted_amount": "250.00",
            "refunded_amount": "1250.00",
            "refund_method": "bank_transfer"
        }))
        .await
        .assert_unprocessable();

    // Valid settlement (250 deducted + 1250 refunded == 1500 original) marks booking completed
    app.post(format!("/api/admin/bookings/{}/settle-security", booking_1.id))
        .acting_as(&admin)
        .json(json!({
            "deducted_amount": "250.00",
            "refunded_amount": "1250.00",
            "deduction_reason": "تلف سماعة المجلس",
            "refund_method": "bank_transfer"
        }))
        .await
        .assert_created()
        .assert_json_path("booking.status", "completed")
        .assert_json_path("settlement.original_security_amount", "1500.00")
        .assert_json_path("settlement.deducted_amount", "250.00")
        .assert_json_path("settlement.refunded_amount", "1250.00");

    // Admin bookings filter by status and search works
    let completed_list = app
        .get("/api/admin/bookings?status=completed&search=السديري")
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    assert_eq!(completed_list.as_array().unwrap().len(), 1);
    assert_eq!(completed_list[0]["id"], booking_1.id);

    // Financial summary strictly separates net rent revenue from held security custody
    let today = laravel::time::today();
    let from = today.minus(1.day());
    let to = today.plus(1.day());

    app.get(format!("/api/admin/reports/financials?from={from}&to={to}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json(json!({
            "currency": "SAR",
            "from": from.to_string(),
            "to": to.to_string(),
            "booking_deposits_total": "1500.00",
            "remaining_rent_total": "3000.00",
            "net_rent_revenue": "4500.00",
            "held_security_custody": "1000.00",
            "total_refunded_security_deposits": "1250.00",
            "total_damage_deductions": "250.00"
        }));

    Ok(())
}

#[laravel::test]
async fn admin_can_manage_and_update_resorts(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let resort = create!(Resort::factory() {
        name: "استراحة اليمامة",
        price_per_day: Decimal::from(1400),
    })
    .await?;

    app.patch(format!("/api/admin/resorts/{}", resort.id))
        .acting_as(&admin)
        .json(json!({
            "price_per_day": "1950.00",
            "features": ["مسبح مدفأ", "مجلس ملكي"],
            "is_active": false
        }))
        .await
        .assert_ok()
        .assert_json_path("price_per_day", "1950.00")
        .assert_json_path("is_active", false);

    // Reject javascript: URL injection in map_url
    app.patch(format!("/api/admin/resorts/{}", resort.id))
        .acting_as(&admin)
        .json(json!({
            "map_url": "javascript:alert(1)"
        }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn database_seeder_populates_admin_user_resorts_and_all_booking_stages(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;
    // Verify seeder idempotency when executed a second time
    app.seed(seeders::database).await;

    let admin = User::first_where(User::email.eq("admin@resorts.sa"))
        .await?
        .expect("seeded admin user");
    assert!(admin.is_admin);

    let resorts = app.get("/api/resorts").await.assert_ok().json();
    let resorts = resorts.as_array().unwrap();
    assert_eq!(resorts.len(), 3);

    // Every seeded image path must return 200 OK as a static asset
    let mut seed_image_count = 0usize;
    for resort in resorts {
        for image_url in resort["images"].as_array().unwrap() {
            let url = image_url.as_str().unwrap();
            assert!(url.starts_with("/uploads/resorts/seed/"));
            app.get(url)
                .await
                .assert_ok()
                .assert_header("content-type", "image/png");
            seed_image_count += 1;
        }
    }
    assert_eq!(seed_image_count, 9);

    let bookings = app
        .get("/api/admin/bookings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    let bookings = bookings.as_array().unwrap();
    assert_eq!(bookings.len(), 5);

    assert!(bookings.iter().any(|b| b["status"] == "pending"));
    assert!(bookings.iter().any(|b| b["status"] == "confirmed"));
    assert!(bookings.iter().any(|b| b["status"] == "checked_in"));
    assert!(bookings.iter().any(|b| b["status"] == "completed"));

    // All 4 financial KPI figures are populated and non-zero
    let today = laravel::time::today();
    let from = today.minus(1.day());
    let to = today.plus(1.day());
    app.get(format!("/api/admin/reports/financials?from={from}&to={to}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("net_rent_revenue", "9125.00")
        .assert_json_path("held_security_custody", "1000.00")
        .assert_json_path("total_refunded_security_deposits", "400.00")
        .assert_json_path("total_damage_deductions", "100.00");

    Ok(())
}
