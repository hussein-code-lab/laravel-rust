use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{admin, booking_tracking, bookings, resort_availability, resorts};
use crate::http::middleware::admin_api_auth;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    // Public endpoints
    route.get("/resorts", resorts::index);
    route.get("/resorts/{resort:slug}", resorts::show);
    route.get("/resorts/{resort}/availability", resort_availability::show);
    route
        .post("/bookings", bookings::store)
        .middleware(Throttle::per_minute(10).bucket("public_bookings"));
    route
        .post("/bookings/track", booking_tracking::store)
        .middleware(Throttle::per_minute(15).bucket("public_booking_track"));

    // Protected admin API endpoints
    route.prefix("/admin").middleware(admin_api_auth()).group(|route| {
        route.get("/bookings", admin::bookings::index);
        route.post("/bookings/{booking}/confirm", admin::booking_confirmations::store);
        route.post("/bookings/{booking}/payments", admin::booking_payments::store);
        route.post(
            "/bookings/{booking}/settle-security",
            admin::security_settlements::store,
        );
        route.get("/reports/financials", admin::financial_reports::show);
        route.get("/resorts", admin::resorts::index);
        route.patch("/resorts/{resort}", admin::resorts::update);
        route
            .post("/resorts/{resort}/images", admin::resort_images::store)
            .middleware(LimitUploads::megabytes(65));
        route.delete("/resorts/{resort}/images", admin::resort_images::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
