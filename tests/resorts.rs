use app::models::{Booking, BookingStatus, Resort};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;

#[laravel::test]
async fn public_resorts_index_returns_only_active_resorts(app: Application) -> laravel::Result<()> {
    let active = create!(Resort::factory() {
        name: "استراحة النخيل",
        slug: "palm-lounge",
        price_per_day: Decimal::from(1600),
    })
    .await?;

    Resort::factory().inactive().create().await?;

    let body = app.get("/api/resorts").await.assert_ok().json();
    let resorts = body.as_array().expect("resorts array");

    assert_eq!(resorts.len(), 1);
    assert_eq!(resorts[0]["id"], active.id);
    assert_eq!(resorts[0]["slug"], "palm-lounge");

    Ok(())
}

#[laravel::test]
async fn public_resort_show_resolves_by_slug_and_hides_inactive(app: Application) -> laravel::Result<()> {
    let active = create!(Resort::factory() {
        slug: "al-yasmin-chalet",
        price_per_day: Decimal::from(2100),
    })
    .await?;

    let inactive = create!(Resort::factory().inactive() {
        slug: "hidden-chalet",
    })
    .await?;

    app.get("/api/resorts/al-yasmin-chalet")
        .await
        .assert_ok()
        .assert_json_path("id", active.id)
        .assert_json_path("slug", "al-yasmin-chalet");

    app.get(format!("/api/resorts/{}", inactive.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn availability_blocks_only_confirmed_and_checked_in_and_allows_same_day_turnover(
    app: Application,
) -> laravel::Result<()> {
    let resort = Resort::factory().create().await?;

    // Confirmed: May 10..12 blocks nights May 10 and May 11 (May 12 is free for turnover)
    create!(Booking::factory().confirmed() {
        resort: &resort,
        check_in_date: "2026-05-10".parse::<Date>()?,
        days_count: 2_i32,
        check_out_date: "2026-05-12".parse::<Date>()?,
    })
    .await?;

    // Checked-in spanning across month boundary: May 30..June 2 blocks May 30 & May 31 in May
    create!(Booking::factory().checked_in() {
        resort: &resort,
        check_in_date: "2026-05-30".parse::<Date>()?,
        days_count: 3_i32,
        check_out_date: "2026-06-02".parse::<Date>()?,
    })
    .await?;

    // Pending, completed, and cancelled bookings must NOT block dates
    create!(Booking::factory() {
        resort: &resort,
        check_in_date: "2026-05-15".parse::<Date>()?,
        days_count: 2_i32,
        check_out_date: "2026-05-17".parse::<Date>()?,
        status: BookingStatus::Pending,
    })
    .await?;

    create!(Booking::factory().completed() {
        resort: &resort,
        check_in_date: "2026-05-03".parse::<Date>()?,
        days_count: 1_i32,
        check_out_date: "2026-05-04".parse::<Date>()?,
    })
    .await?;

    create!(Booking::factory().cancelled() {
        resort: &resort,
        check_in_date: "2026-05-20".parse::<Date>()?,
        days_count: 2_i32,
        check_out_date: "2026-05-22".parse::<Date>()?,
    })
    .await?;

    let body = app
        .get(format!("/api/resorts/{}/availability?month=2026-05", resort.id))
        .await
        .assert_ok()
        .json();
    assert_eq!(body["resort_id"], resort.id);
    assert_eq!(body["month"], "2026-05");
    assert_eq!(
        body["unavailable_dates"],
        json!(["2026-05-10", "2026-05-11", "2026-05-30", "2026-05-31"])
    );

    // Invalid month format returns 422
    app.get(format!("/api/resorts/{}/availability?month=2026-13", resort.id))
        .await
        .assert_unprocessable();

    Ok(())
}
