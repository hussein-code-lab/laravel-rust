use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use laravel::view::View;

use crate::http::handlers::admin::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct AdminLogin {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> View {
    view("admin.login", ())
}

pub async fn store(auth: Auth<User>, input: ValidRequest<AdminLogin>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("admin_login:{}|{}", input.email, input.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = auth.validate(&input.email, &input.password).await? else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "بيانات الدخول غير صحيحة.");
    };

    if !user.is_admin {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "هذا الحساب لا يملك صلاحيات الدخول للوحة الإدارة.");
    }

    auth.login(&user).remember(input.remember).await?;
    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(redirect!(create))
}
