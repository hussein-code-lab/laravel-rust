use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{admin, bookings, resort_availability, resorts};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/resorts", resorts::index);
    route.get("/resorts/{resort:slug}", resorts::show);
    route.get("/resorts/{resort}/availability", resort_availability::show);
    route.post("/bookings", bookings::store);

    route.prefix("/admin").group(|route| {
        route.get("/bookings", admin::bookings::index);
        route.post("/bookings/{booking}/confirm", admin::booking_confirmations::store);
        route.post("/bookings/{booking}/payments", admin::booking_payments::store);
        route.post(
            "/bookings/{booking}/settle-security",
            admin::security_settlements::store,
        );
        route.get("/reports/financials", admin::financial_reports::show);
    });

    route.fallback(async || laravel::abort(404));
}
