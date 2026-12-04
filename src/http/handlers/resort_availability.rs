use laravel::prelude::*;

use crate::models::Resort;
use crate::services::{AvailabilityService, MonthlyAvailability};

#[laravel::query]
pub struct AvailabilityQuery {
    pub month: String,
}

pub async fn show(
    resort: Resort,
    Query(query): Query<AvailabilityQuery>,
) -> laravel::Result<Json<MonthlyAvailability>> {
    let availability = AvailabilityService::unavailable_dates_for_month(resort.id, &query.month).await?;

    Ok(Json(availability))
}
