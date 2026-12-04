use laravel::prelude::*;

use crate::services::{BookingService, TrackedBookingResult};

#[laravel::input]
#[validate(anyone)]
pub struct TrackBooking {
    #[transform(uppercase)]
    #[validate(required, min_length(4), max_length(40))]
    pub booking_reference: String,
    #[validate(required, min_length(9), max_length(25))]
    pub customer_phone: String,
}

pub async fn store(Valid(input): Valid<TrackBooking>) -> laravel::Result<Json<TrackedBookingResult>> {
    let result = BookingService::track_public_booking(&input.booking_reference, &input.customer_phone).await?;

    Ok(Json(result))
}
