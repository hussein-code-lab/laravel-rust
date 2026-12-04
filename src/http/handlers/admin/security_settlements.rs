use laravel::http::Created;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Booking, RefundMethod};
use crate::services::{PaymentAndSettlementService, SecuritySettlementResult, SettleSecurity};

fn zero_decimal() -> Decimal {
    Decimal::from(0)
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreSecuritySettlement {
    #[serde(default = "zero_decimal")]
    pub deducted_amount: Decimal,
    #[validate(required)]
    pub refunded_amount: Decimal,
    #[validate(max_length(1000))]
    pub deduction_reason: Option<String>,
    #[validate(required)]
    pub refund_method: RefundMethod,
    pub settled_at: Option<Timestamp>,
}

pub async fn store(
    booking: Booking,
    Valid(input): Valid<StoreSecuritySettlement>,
) -> laravel::Result<Created<SecuritySettlementResult>> {
    let result = PaymentAndSettlementService::settle_security_deposit(
        booking.id,
        SettleSecurity {
            deducted_amount: input.deducted_amount,
            refunded_amount: input.refunded_amount,
            deduction_reason: input.deduction_reason,
            refund_method: input.refund_method,
            settled_at: input.settled_at,
        },
    )
    .await?;

    Ok(Created(result))
}
