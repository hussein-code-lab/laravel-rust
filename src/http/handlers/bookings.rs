use laravel::http::Created;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::models::Resort;
use crate::services::{BookingService, CreatePublicBooking, PublicBookingResult};

#[laravel::input]
#[validate(anyone)]
pub struct StoreBooking {
    #[validate(required, exists(Resort::id))]
    pub resort_id: u64,
    #[validate(required, min_length(2), max_length(150))]
    pub customer_name: String,
    #[validate(required, min_length(9), max_length(20))]
    pub customer_phone: String,
    #[validate(required, today_or_after)]
    pub check_in_date: Date,
    #[validate(required, min_value(1), max_value(90))]
    pub days_count: i32,
    #[validate(max_length(1000))]
    pub notes: Option<String>,
}

pub async fn store(Valid(input): Valid<StoreBooking>) -> laravel::Result<Created<PublicBookingResult>> {
    let result = BookingService::create_public_booking(CreatePublicBooking {
        resort_id: input.resort_id,
        customer_name: input.customer_name,
        customer_phone: input.customer_phone,
        check_in_date: input.check_in_date,
        days_count: input.days_count,
        notes: input.notes,
    })
    .await?;

    Ok(Created(result))
}
