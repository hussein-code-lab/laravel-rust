use laravel::prelude::*;

use crate::models::Resort;

pub async fn index() -> laravel::Result<Json<Vec<Resort>>> {
    let resorts = Resort::query()
        .filter(Resort::active())
        .order_by(Resort::id)
        .get()
        .await?;

    Ok(Json(resorts))
}

pub async fn show(resort: Resort) -> laravel::Result<Json<Resort>> {
    if !resort.is_active {
        laravel::abort!(404);
    }

    Ok(Json(resort))
}
