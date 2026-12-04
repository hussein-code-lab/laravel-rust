use app::models::{
    Booking, BookingPayment, BookingStatus, PaymentMethod, PaymentStage, RefundMethod, Resort, SecuritySettlement,
};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_track_page_renders_rtl_arabic_with_zero_admin_links(app: Application) {
    app.get("/track")
        .await
        .assert_ok()
        .assert_see(r#"lang="ar" dir="rtl""#)
        .assert_see("تتبع حجزك والدفعات المالية")
        .assert_dont_see("/admin");
}

#[laravel::test]
async fn guest_can_track_booking_with_matching_reference_and_phone_without_exposing_internal_notes(
    app: Application,
) -> laravel::Result<()> {
    let resort = create!(Resort::factory() {
        name: "شاليه الدرعية الملكي",
        slug: "diriyah-track-test",
        whatsapp_number: "966501112233",
        map_url: "https://maps.google.com/?q=24.7346,46.5754",
    })
    .await?;

    let check_in = laravel::time::today().minus(3.days());
    let booking = create!(Booking::factory().completed() {
        booking_reference: "BK-2026-TRK1",
        resort: &resort,
        customer_name: "سلمان القحطاني",
        customer_phone: "0552223344",
        check_in_date: check_in,
        days_count: 2_i32,
        check_out_date: check_in.plus(2.days()),
        total_rent_amount: Decimal::from(3000),
        notes: Some("ملاحظة إدارية داخلية سرية".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-TRK-001",
        booking: &booking,
        payment_stage: PaymentStage::BookingDeposit,
        amount: Decimal::from(1000),
        payment_method: PaymentMethod::BankTransfer,
        paid_at: laravel::now().minus(5.days()),
        notes: Some("ملاحظة دفعة داخلية".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-TRK-002",
        booking: &booking,
        payment_stage: PaymentStage::RemainingRent,
        amount: Decimal::from(2000),
        payment_method: PaymentMethod::PaymentLink,
        paid_at: laravel::now().minus(3.days()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-TRK-003",
        booking: &booking,
        payment_stage: PaymentStage::SecurityDeposit,
        amount: Decimal::from(1000),
        payment_method: PaymentMethod::Cash,
        paid_at: laravel::now().minus(3.days()),
    })
    .await?;

    create!(SecuritySettlement {
        booking: &booking,
        original_security_amount: Decimal::from(1000),
        deducted_amount: Decimal::from(150),
        refunded_amount: Decimal::from(850),
        deduction_reason: Some("تلف مصباح خارجي".to_owned()),
        refund_method: RefundMethod::BankTransfer,
        settled_at: laravel::now().minus(1.day()),
    })
    .await?;

    // Matching reference (case-insensitive) + normalized international Saudi phone succeeds
    let response = app
        .post("/api/bookings/track")
        .json(json!({
            "booking_reference": "bk-2026-trk1",
            "customer_phone": "+966 55 222 3344"
        }))
        .await;

    response
        .assert_ok()
        .assert_json_path("booking_reference", "BK-2026-TRK1")
        .assert_json_path("status", "completed")
        .assert_json_path("status_label", "مكتمل")
        .assert_json_path("resort.name", "شاليه الدرعية الملكي")
        .assert_json_path("resort.slug", "diriyah-track-test")
        .assert_json_path("financial_summary.total_rent_amount", "3000.00")
        .assert_json_path("financial_summary.total_rent_paid", "3000.00")
        .assert_json_path("financial_summary.remaining_rent_due", "0.00")
        .assert_json_path("financial_summary.security_deposit_paid", "1000.00")
        .assert_json_path("financial_summary.security_settlement.refunded_amount", "850.00")
        .assert_json_path("financial_summary.security_settlement.deducted_amount", "150.00")
        .assert_dont_see("ملاحظة إدارية داخلية سرية")
        .assert_dont_see("ملاحظة دفعة داخلية");

    let body = response.json();
    assert_eq!(body["payments"].as_array().unwrap().len(), 3);
    assert!(
        body["whatsapp_url"]
            .as_str()
            .unwrap()
            .starts_with("https://wa.me/966501112233?text=")
    );

    // Mismatched phone returns generic 404 Arabic error
    app.post("/api/bookings/track")
        .json(json!({
            "booking_reference": "BK-2026-TRK1",
            "customer_phone": "0509999999"
        }))
        .await
        .assert_not_found()
        .assert_json_path("message", "لم يتم العثور على حجز مطابق للبيانات المدخلة");

    // Non-existent reference returns the exact same generic 404 Arabic error
    app.post("/api/bookings/track")
        .json(json!({
            "booking_reference": "BK-2026-NOPE",
            "customer_phone": "0552223344"
        }))
        .await
        .assert_not_found()
        .assert_json_path("message", "لم يتم العثور على حجز مطابق للبيانات المدخلة");

    Ok(())
}

#[laravel::test]
async fn booking_tracking_endpoint_is_rate_limited(app: Application) -> laravel::Result<()> {
    let resort = Resort::factory().create().await?;
    create!(Booking::factory() {
        booking_reference: "BK-2026-LIM1",
        resort: &resort,
        customer_phone: "0501234567",
        status: BookingStatus::Pending,
    })
    .await?;

    for _ in 0..15 {
        app.post("/api/bookings/track")
            .json(json!({
                "booking_reference": "BK-2026-LIM1",
                "customer_phone": "0509998888"
            }))
            .await
            .assert_not_found();
    }

    // 16th attempt within the same minute must be throttled with 429 Too Many Requests
    app.post("/api/bookings/track")
        .json(json!({
            "booking_reference": "BK-2026-LIM1",
            "customer_phone": "0501234567"
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);

    Ok(())
}
