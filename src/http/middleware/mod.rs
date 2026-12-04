mod handle_inertia_requests;

use laravel::auth::{Auth, Authenticate};
use laravel::cookie::EncryptCookies;
use laravel::http::middleware::PreventRequestForgery;
use laravel::http::{MiddlewareGroup, Next, middleware};
use laravel::prelude::*;
use laravel::session::StartSession;

use crate::models::User;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn ensure_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(401);
    };

    if !user.is_admin {
        laravel::abort!(403, "صلاحيات الإدارة مطلوبة للوصول.");
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let is_admin_path = request.path().starts_with("/admin") || request.path().starts_with("/api/admin");

    let response = next.run(request).await.with_headers([
        ("referrer-policy", "strict-origin-when-cross-origin"),
        ("permissions-policy", "geolocation=(), microphone=(), camera=()"),
        ("x-xss-protection", "0"),
    ]);

    if is_admin_path {
        response.with_header("cache-control", "no-store, private")
    } else {
        response
    }
}

pub fn admin_api_auth() -> MiddlewareGroup {
    MiddlewareGroup::new()
        .with(EncryptCookies::default())
        .with(StartSession)
        .with(PreventRequestForgery::new())
        .with(Authenticate)
        .with(ensure_admin)
}
