use laravel::errors::Status;
use laravel::numeric::Decimal;
use laravel::time::civil::Date;

use crate::models::BookingStatus;

#[derive(Debug, thiserror::Error, Status)]
pub enum BookingError {
    #[error("This resort is currently inactive and cannot accept bookings.")]
    #[status(422)]
    ResortInactive,

    #[error("The resort is unavailable from {check_in} to {check_out}.")]
    #[status(409)]
    DateConflict { check_in: Date, check_out: Date },

    #[error("Cannot {action} a booking with status `{from:?}`.")]
    #[status(422)]
    InvalidStatusTransition { from: BookingStatus, action: &'static str },

    #[error("Payment amount must be greater than zero.")]
    #[status(422)]
    InvalidAmount,

    #[error("Cannot record payment: {reason}")]
    #[status(422)]
    PaymentNotAllowed { reason: &'static str },

    #[error("Rent payment exceeds remaining rent balance of {remaining} SAR.")]
    #[status(422)]
    RentOverpayment { remaining: Decimal },

    #[error("A payment with receipt number `{0}` already exists.")]
    #[status(409)]
    DuplicateReceiptNumber(String),

    #[error("No security deposit has been collected for this booking.")]
    #[status(422)]
    SecurityDepositNotCollected,

    #[error("Security deposit for this booking has already been settled.")]
    #[status(409)]
    SecurityAlreadySettled,

    #[error("A deduction reason is required when deducted_amount is greater than zero.")]
    #[status(422)]
    DeductionReasonRequired,

    #[error(
        "Settlement mismatch: deducted ({deducted}) + refunded ({refunded}) must equal collected security deposit ({original})."
    )]
    #[status(422)]
    SettlementAmountMismatch {
        original: Decimal,
        deducted: Decimal,
        refunded: Decimal,
    },

    #[error("The month parameter must use YYYY-MM format (e.g., 2026-05).")]
    #[status(422)]
    InvalidMonthFormat,

    #[error("The `from` date must be on or before the `to` date.")]
    #[status(422)]
    InvalidDateRange,
}
