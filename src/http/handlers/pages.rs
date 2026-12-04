use laravel::prelude::*;
use laravel::view::View;

use crate::models::Resort;

pub async fn home() -> View {
    view("portal.home", ())
}

pub async fn track() -> View {
    view("portal.track", ())
}

pub async fn show_resort(resort: Resort) -> laravel::Result<View> {
    if !resort.is_active {
        laravel::abort!(404);
    }

    Ok(view(
        "portal.resort",
        data! {
            resort_slug => resort.slug,
            resort_name => resort.name,
        },
    ))
}
