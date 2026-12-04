use laravel::prelude::*;

use crate::models::Booking;
use crate::services::{BookingConfirmationResult, PaymentAndSettlementService};

pub async fn store(booking: Booking) -> laravel::Result<Json<BookingConfirmationResult>> {
    let result = PaymentAndSettlementService::confirm_booking(booking.id).await?;

    Ok(Json(result))
}
