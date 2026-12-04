use app::models::{Booking, Resort, User};
use app::seeders;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn public_portal_pages_render_rtl_arabic_with_zero_admin_references_and_security_headers(
    app: Application,
) -> laravel::Result<()> {
    let resort = create!(Resort::factory() {
        name: "شاليه النخيل الملكي",
        slug: "royal-palm-chalet",
    })
    .await?;

    let inactive = create!(Resort::factory().inactive() {
        slug: "hidden-resort",
    })
    .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_header("x-frame-options", "SAMEORIGIN")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("referrer-policy", "strict-origin-when-cross-origin")
        .assert_see(r#"lang="ar" dir="rtl""#)
        .assert_see("منصة حجز الاستراحات والمنتجعات")
        .assert_dont_see("/admin");

    app.get(format!("/resorts/{}", resort.slug))
        .await
        .assert_ok()
        .assert_see(r#"lang="ar" dir="rtl""#)
        .assert_see("شاليه النخيل الملكي")
        .assert_dont_see("/admin");

    app.get(format!("/resorts/{}", inactive.slug)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn admin_web_routes_require_authenticated_admin_and_support_session_login_logout(
    app: Application,
) -> laravel::Result<()> {
    app.seed(seeders::database).await;
    let booking = Booking::query().first_or_fail().await?;
    let regular_user = User::factory().create().await?;

    // Unauthenticated guests are redirected to /admin/login
    app.get("/admin").await.assert_redirect_to("/admin/login");
    app.get("/admin/bookings").await.assert_redirect_to("/admin/login");
    app.get("/admin/resorts").await.assert_redirect_to("/admin/login");
    app.get(format!("/admin/bookings/{}/receipt", booking.id))
        .await
        .assert_redirect_to("/admin/login");

    // Non-admin user gets 403 Forbidden
    app.get("/admin").acting_as(&regular_user).await.assert_forbidden();

    // Login page renders cleanly
    app.get("/admin/login")
        .await
        .assert_ok()
        .assert_see("بوابة إدارة الاستراحات");

    // Real session login as seeded admin@resorts.sa
    let login_response = app
        .post("/admin/login")
        .form([("email", "admin@resorts.sa"), ("password", "Password123!")])
        .await;

    login_response.assert_redirect_to("/admin");

    // Authenticated session accesses all admin pages and admin APIs
    app.get("/admin")
        .with_cookies_from(&login_response)
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store, private")
        .assert_see("الملخص التنفيذي وعهدة التأمين");

    app.get("/admin/bookings")
        .with_cookies_from(&login_response)
        .await
        .assert_ok()
        .assert_see("إدارة الحجوزات والدفعات الثلاثية");

    app.get("/admin/resorts")
        .with_cookies_from(&login_response)
        .await
        .assert_ok()
        .assert_see("إدارة الاستراحات والأسعار ومعرض الصور");

    app.get(format!("/admin/bookings/{}/receipt", booking.id))
        .with_cookies_from(&login_response)
        .await
        .assert_ok()
        .assert_see(&booking.booking_reference);

    app.get("/api/admin/bookings")
        .with_cookies_from(&login_response)
        .await
        .assert_ok();

    // Logout clears session
    let logout_response = app.post("/admin/logout").with_cookies_from(&login_response).await;

    logout_response.assert_redirect_to("/admin/login");

    app.get("/api/admin/bookings")
        .with_cookies_from(&logout_response)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn public_booking_endpoint_is_rate_limited(app: Application) -> laravel::Result<()> {
    let resort = Resort::factory().create().await?;
    let check_in = laravel::time::today().plus(30.days());

    for idx in 0..10 {
        app.post("/api/bookings")
            .json(json!({
                "resort_id": resort.id,
                "customer_name": format!("عميل تجريبي {idx}"),
                "customer_phone": "0501234567",
                "check_in_date": check_in.plus(i64::from(idx).days()).to_string(),
                "days_count": 1
            }))
            .await
            .assert_created();
    }

    // 11th request within the same minute must be throttled with 429 Too Many Requests
    app.post("/api/bookings")
        .json(json!({
            "resort_id": resort.id,
            "customer_name": "عميل متجاوز للحد",
            "customer_phone": "0501234567",
            "check_in_date": check_in.plus(15.days()).to_string(),
            "days_count": 1
        }))
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);

    Ok(())
}
