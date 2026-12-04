use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::view::View;

use crate::models::{Booking, PaymentStage};

pub async fn show(mut booking: Booking) -> laravel::Result<View> {
    booking
        .load((Booking::resort, Booking::payments, Booking::security_settlement))
        .await?;

    let mut paid_rent = Decimal::from(0);
    let mut security_collected = Decimal::from(0);

    for payment in booking.payments.iter() {
        match payment.payment_stage {
            PaymentStage::BookingDeposit | PaymentStage::RemainingRent => {
                paid_rent = &paid_rent + &payment.amount;
            }
            PaymentStage::SecurityDeposit => {
                security_collected = &security_collected + &payment.amount;
            }
        }
    }

    let total_rent = booking.total_rent_amount.with_scale(2);
    let paid_rent = paid_rent.with_scale(2);
    let remaining_rent = (&total_rent - &paid_rent).max(Decimal::from(0)).with_scale(2);
    let security_collected = security_collected.with_scale(2);
    let printed_on = laravel::time::today().to_string();

    Ok(view(
        "admin.receipt",
        data! {
            booking,
            total_rent => total_rent.to_string(),
            paid_rent => paid_rent.to_string(),
            remaining_rent => remaining_rent.to_string(),
            security_collected => security_collected.to_string(),
            printed_on,
        },
    ))
}
