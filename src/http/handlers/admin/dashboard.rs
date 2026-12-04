use laravel::prelude::*;
use laravel::view::View;

use crate::models::User;

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> View {
    view(
        "admin.dashboard",
        data! {
            admin_name => user.name,
            admin_email => user.email,
            active_nav => "dashboard",
        },
    )
}
