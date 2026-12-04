use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, pages};
use crate::http::middleware::ensure_admin;

pub fn routes(route: &mut Router) {
    // Public luxury customer portal
    route.get("/", pages::home);
    route.get("/resorts/{resort:slug}", pages::show_resort);
    route.get("/track", pages::track);

    // Admin authentication (guests only)
    route
        .prefix("/admin")
        .middleware(RedirectIfAuthenticated)
        .group(|route| {
            route.get("/login", admin::auth::create);
            route.post("/login", admin::auth::store);
        });

    // Protected admin workspace
    route
        .prefix("/admin")
        .middleware((Authenticate, ensure_admin))
        .group(|route| {
            route.post("/logout", admin::auth::destroy);
            route.get("/", admin::dashboard::show);
            route.get("/bookings", admin::pages::bookings);
            route.get("/bookings/{booking}/receipt", admin::booking_receipts::show);
            route.get("/resorts", admin::pages::resorts);
        });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
