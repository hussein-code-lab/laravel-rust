use app::models::{Booking, Resort};
use app::services::BookingService;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_can_request_a_booking_and_receive_an_arabic_whatsapp_url(app: Application) -> laravel::Result<()> {
    let resort = create!(Resort::factory() {
        name: "شاليه الدرعية الملكي",
        price_per_day: Decimal::from(1800),
        whatsapp_number: "+966 50 111 2233",
        map_url: "https://maps.google.com/?q=24.7346,46.5754",
    })
    .await?;

    let check_in = laravel::time::today().plus(14.days());
    let expected_check_out = check_in.plus(3.days());

    let body = app
        .post("/api/bookings")
        .json(json!({
            "resort_id": resort.id,
            "customer_name": "فهد بن محمد السبيعي",
            "customer_phone": "0509998877",
            "check_in_date": check_in.to_string(),
            "days_count": 3,
            "notes": "وصول الساعة 4 عصراً"
        }))
        .await
        .assert_created()
        .json();
    let booking = &body["booking"];
    let whatsapp_url = body["whatsapp_url"].as_str().expect("whatsapp_url");

    assert_eq!(booking["resort_id"], resort.id);
    assert_eq!(booking["status"], "pending");
    assert_eq!(booking["check_in_date"], check_in.to_string());
    assert_eq!(booking["check_out_date"], expected_check_out.to_string());
    assert_eq!(booking["days_count"], 3);
    assert_eq!(booking["total_rent_amount"], "5400.00");

    let reference = booking["booking_reference"].as_str().expect("booking_reference");
    assert!(reference.starts_with(&format!("BK-{}-", check_in.year())));

    assert!(whatsapp_url.starts_with("https://wa.me/966501112233?text="));
    assert!(whatsapp_url.contains(reference));
    assert!(whatsapp_url.contains("5400.00"));
    assert!(whatsapp_url.contains("24.7346"));

    app.assert_database_has(
        "bookings",
        json!({
            "booking_reference": reference,
            "resort_id": resort.id,
            "status": "pending",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn booking_request_enforces_overlap_and_allows_same_day_turnover_and_pending_overlap(
    app: Application,
) -> laravel::Result<()> {
    let resort = Resort::factory().create().await?;
    let base_date = laravel::time::today().plus(20.days());

    // Confirmed booking occupies [base_date, base_date + 2)
    create!(Booking::factory().confirmed() {
        resort: &resort,
        check_in_date: base_date,
        days_count: 2_i32,
        check_out_date: base_date.plus(2.days()),
    })
    .await?;

    // Overlapping request [base_date + 1, base_date + 3) must fail with 409 Conflict
    app.post("/api/bookings")
        .json(json!({
            "resort_id": resort.id,
            "customer_name": "خالد الحربي",
            "customer_phone": "0551112233",
            "check_in_date": base_date.plus(1.day()).to_string(),
            "days_count": 2
        }))
        .await
        .assert_status(StatusCode::CONFLICT);

    // Same-day turnover starting on check_out_date [base_date + 2, base_date + 4) must succeed
    app.post("/api/bookings")
        .json(json!({
            "resort_id": resort.id,
            "customer_name": "تركي العنزي",
            "customer_phone": "0554445566",
            "check_in_date": base_date.plus(2.days()).to_string(),
            "days_count": 2
        }))
        .await
        .assert_created();

    // A second pending request on the same unconfirmed dates must also be allowed until one is confirmed
    app.post("/api/bookings")
        .json(json!({
            "resort_id": resort.id,
            "customer_name": "سعد المطيري",
            "customer_phone": "0557778899",
            "check_in_date": base_date.plus(2.days()).to_string(),
            "days_count": 2
        }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn booking_request_validates_fields_and_rejects_inactive_resort(app: Application) -> laravel::Result<()> {
    let inactive = Resort::factory().inactive().create().await?;
    let future_date = laravel::time::today().plus(5.days());

    // Invalid days_count = 0 returns 422
    app.post("/api/bookings")
        .json(json!({
            "resort_id": inactive.id,
            "customer_name": "ناصر",
            "customer_phone": "0501234567",
            "check_in_date": future_date.to_string(),
            "days_count": 0
        }))
        .await
        .assert_unprocessable();

    // Inactive resort returns 422
    app.post("/api/bookings")
        .json(json!({
            "resort_id": inactive.id,
            "customer_name": "ناصر الدوسري",
            "customer_phone": "0501234567",
            "check_in_date": future_date.to_string(),
            "days_count": 2
        }))
        .await
        .assert_unprocessable();

    assert_eq!(BookingService::clean_whatsapp_phone("050-123-4567"), "966501234567");
    assert_eq!(BookingService::clean_whatsapp_phone("+966 55 987 6543"), "966559876543");

    Ok(())
}
