use laravel::prelude::*;
use laravel::view::View;

use crate::models::User;

pub async fn bookings(Authenticated(user): Authenticated<User>) -> View {
    view(
        "admin.bookings",
        data! {
            admin_name => user.name,
            admin_email => user.email,
            active_nav => "bookings",
        },
    )
}

pub async fn resorts(Authenticated(user): Authenticated<User>) -> View {
    view(
        "admin.resorts",
        data! {
            admin_name => user.name,
            admin_email => user.email,
            active_nav => "resorts",
        },
    )
}
