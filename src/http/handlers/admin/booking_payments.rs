use laravel::http::Created;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Booking, PaymentMethod, PaymentStage};
use crate::services::{PaymentAndSettlementService, RecordPayment, RecordedPaymentResult};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreBookingPayment {
    #[validate(required)]
    pub payment_stage: PaymentStage,
    #[validate(required)]
    pub amount: Decimal,
    #[validate(required)]
    pub payment_method: PaymentMethod,
    #[validate(max_length(100))]
    pub receipt_number: Option<String>,
    pub paid_at: Option<Timestamp>,
    #[validate(max_length(255))]
    pub notes: Option<String>,
}

pub async fn store(
    booking: Booking,
    Valid(input): Valid<StoreBookingPayment>,
) -> laravel::Result<Created<RecordedPaymentResult>> {
    let result = PaymentAndSettlementService::record_payment(
        booking.id,
        RecordPayment {
            payment_stage: input.payment_stage,
            amount: input.amount,
            payment_method: input.payment_method,
            receipt_number: input.receipt_number,
            paid_at: input.paid_at,
            notes: input.notes,
        },
    )
    .await?;

    Ok(Created(result))
}
