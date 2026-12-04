use laravel::testing::prelude::*;

#[laravel::test]
async fn the_customer_portal_renders_rtl_arabic_ui(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see(r#"lang="ar" dir="rtl""#)
        .assert_see("استراحات وشاليهات المملكة")
        .assert_see("/api/resorts")
        .assert_see("/api/bookings");
}

#[laravel::test]
async fn the_admin_dashboard_renders_rtl_arabic_ui(app: Application) {
    app.get("/admin")
        .await
        .assert_ok()
        .assert_see(r#"lang="ar" dir="rtl""#)
        .assert_see("لوحة الإدارة والعهد المالية")
        .assert_see("/api/admin/bookings")
        .assert_see("/api/admin/reports/financials");
}
