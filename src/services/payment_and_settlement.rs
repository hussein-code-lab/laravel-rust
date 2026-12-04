use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::{
    Booking, BookingPayment, BookingStatus, PaymentMethod, PaymentStage, RefundMethod, Resort, SecuritySettlement,
};
use crate::services::{AvailabilityService, BookingService};
use crate::support::BookingError;

#[derive(Debug, Clone)]
pub struct RecordPayment {
    pub payment_stage: PaymentStage,
    pub amount: Decimal,
    pub payment_method: PaymentMethod,
    pub receipt_number: Option<String>,
    pub paid_at: Option<Timestamp>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SettleSecurity {
    pub deducted_amount: Decimal,
    pub refunded_amount: Decimal,
    pub deduction_reason: Option<String>,
    pub refund_method: RefundMethod,
    pub settled_at: Option<Timestamp>,
}

#[derive(Debug, Serialize)]
pub struct BookingConfirmationResult {
    pub booking: Booking,
    pub customer_whatsapp_url: String,
}

#[derive(Debug, Serialize)]
pub struct BookingLedgerSummary {
    pub total_rent_amount: Decimal,
    pub total_rent_paid: Decimal,
    pub remaining_rent_due: Decimal,
    pub security_deposit_held: Decimal,
}

#[derive(Debug, Serialize)]
pub struct RecordedPaymentResult {
    pub payment: BookingPayment,
    pub booking: Booking,
    pub ledger: BookingLedgerSummary,
}

#[derive(Debug, Serialize)]
pub struct SecuritySettlementResult {
    pub settlement: SecuritySettlement,
    pub booking: Booking,
}

#[derive(Debug, Serialize)]
pub struct FinancialSummaryReport {
    pub currency: &'static str,
    pub from: Date,
    pub to: Date,
    pub booking_deposits_total: Decimal,
    pub remaining_rent_total: Decimal,
    pub net_rent_revenue: Decimal,
    pub held_security_custody: Decimal,
    pub total_refunded_security_deposits: Decimal,
    pub total_damage_deductions: Decimal,
}

pub struct PaymentAndSettlementService;

impl PaymentAndSettlementService {
    pub async fn confirm_booking(booking_id: u64) -> laravel::Result<BookingConfirmationResult> {
        db::transaction(async |_| {
            let mut booking = Booking::query()
                .filter(Booking::id.eq(booking_id))
                .lock_for_update()
                .first_or_fail()
                .await?;

            // Serialize concurrent confirmations for the same resort to prevent double-booking...
            let resort = Resort::query()
                .filter(Resort::id.eq(booking.resort_id))
                .lock_for_update()
                .first_or_fail()
                .await?;

            if booking.status != BookingStatus::Pending {
                return Err(BookingError::InvalidStatusTransition {
                    from: booking.status,
                    action: "confirm",
                }
                .into());
            }

            AvailabilityService::ensure_available(
                booking.resort_id,
                booking.check_in_date,
                booking.check_out_date,
                Some(booking.id),
            )
            .await?;

            update!(booking {
                status: BookingStatus::Confirmed,
            })
            .await?;

            let customer_whatsapp_url = BookingService::build_customer_confirmation_whatsapp_url(&resort, &booking);

            Ok(BookingConfirmationResult {
                booking,
                customer_whatsapp_url,
            })
        })
        .await
    }

    pub async fn record_payment(booking_id: u64, input: RecordPayment) -> laravel::Result<RecordedPaymentResult> {
        let zero = Decimal::from(0);
        if input.amount <= zero {
            return Err(BookingError::InvalidAmount.into());
        }

        let amount = input.amount.round(2).with_scale(2);

        db::transaction(async |_| {
            let mut booking = Booking::query()
                .filter(Booking::id.eq(booking_id))
                .lock_for_update()
                .first_or_fail()
                .await?;

            // Lock parent resort when a booking deposit can transition `pending` -> `confirmed`...
            if booking.status == BookingStatus::Pending && input.payment_stage == PaymentStage::BookingDeposit {
                Resort::query()
                    .filter(Resort::id.eq(booking.resort_id))
                    .lock_for_update()
                    .first_or_fail()
                    .await?;
            }

            if matches!(booking.status, BookingStatus::Cancelled | BookingStatus::Completed) {
                return Err(BookingError::PaymentNotAllowed {
                    reason: "booking is already cancelled or completed.",
                }
                .into());
            }

            let paid_rent = Self::sum_rent_paid(booking.id).await?;
            let security_collected = Self::sum_security_deposit_collected(booking.id).await?;
            let security_settled = SecuritySettlement::query()
                .filter(SecuritySettlement::booking_id.eq(booking.id))
                .exists()
                .await?;

            match input.payment_stage {
                PaymentStage::BookingDeposit => {
                    let remaining = (&booking.total_rent_amount - &paid_rent).with_scale(2);
                    if amount > remaining {
                        return Err(BookingError::RentOverpayment { remaining }.into());
                    }

                    if booking.status == BookingStatus::Pending {
                        AvailabilityService::ensure_available(
                            booking.resort_id,
                            booking.check_in_date,
                            booking.check_out_date,
                            Some(booking.id),
                        )
                        .await?;

                        update!(booking {
                            status: BookingStatus::Confirmed,
                        })
                        .await?;
                    }
                }
                PaymentStage::RemainingRent => {
                    if !matches!(booking.status, BookingStatus::Confirmed | BookingStatus::CheckedIn) {
                        return Err(BookingError::PaymentNotAllowed {
                            reason: "remaining rent can only be recorded for confirmed or checked-in bookings.",
                        }
                        .into());
                    }

                    let remaining = (&booking.total_rent_amount - &paid_rent).with_scale(2);
                    if amount > remaining {
                        return Err(BookingError::RentOverpayment { remaining }.into());
                    }
                }
                PaymentStage::SecurityDeposit => {
                    if !matches!(booking.status, BookingStatus::Confirmed | BookingStatus::CheckedIn) {
                        return Err(BookingError::PaymentNotAllowed {
                            reason: "security deposit can only be recorded for confirmed or checked-in bookings.",
                        }
                        .into());
                    }

                    if security_settled {
                        return Err(BookingError::SecurityAlreadySettled.into());
                    }
                }
            }

            let paid_at = input.paid_at.unwrap_or_else(|| laravel::now().timestamp());
            let payment = Self::insert_payment(&booking, &input, &amount, paid_at).await?;

            let total_rent_paid = match input.payment_stage {
                PaymentStage::BookingDeposit | PaymentStage::RemainingRent => (&paid_rent + &amount).with_scale(2),
                PaymentStage::SecurityDeposit => paid_rent,
            };

            let security_deposit_held = if security_settled {
                Decimal::from(0).with_scale(2)
            } else if input.payment_stage == PaymentStage::SecurityDeposit {
                (&security_collected + &amount).with_scale(2)
            } else {
                security_collected
            };

            let remaining_rent_due = (&booking.total_rent_amount - &total_rent_paid).with_scale(2);

            Ok(RecordedPaymentResult {
                payment,
                booking: booking.clone(),
                ledger: BookingLedgerSummary {
                    total_rent_amount: booking.total_rent_amount.with_scale(2),
                    total_rent_paid,
                    remaining_rent_due,
                    security_deposit_held,
                },
            })
        })
        .await
    }

    pub async fn settle_security_deposit(
        booking_id: u64,
        input: SettleSecurity,
    ) -> laravel::Result<SecuritySettlementResult> {
        let zero = Decimal::from(0);
        if input.deducted_amount < zero || input.refunded_amount < zero {
            return Err(BookingError::InvalidAmount.into());
        }

        let deducted_amount = input.deducted_amount.round(2).with_scale(2);
        let refunded_amount = input.refunded_amount.round(2).with_scale(2);

        if deducted_amount > zero
            && input
                .deduction_reason
                .as_deref()
                .is_none_or(|reason| reason.trim().is_empty())
        {
            return Err(BookingError::DeductionReasonRequired.into());
        }

        db::transaction(async |_| {
            let mut booking = Booking::query()
                .filter(Booking::id.eq(booking_id))
                .lock_for_update()
                .first_or_fail()
                .await?;

            if !matches!(booking.status, BookingStatus::Confirmed | BookingStatus::CheckedIn) {
                return Err(BookingError::InvalidStatusTransition {
                    from: booking.status,
                    action: "settle security deposit for",
                }
                .into());
            }

            let already_settled = SecuritySettlement::query()
                .filter(SecuritySettlement::booking_id.eq(booking.id))
                .exists()
                .await?;

            if already_settled {
                return Err(BookingError::SecurityAlreadySettled.into());
            }

            let original_security_amount = Self::sum_security_deposit_collected(booking.id).await?;
            if original_security_amount <= zero {
                return Err(BookingError::SecurityDepositNotCollected.into());
            }

            let settled_total = (&deducted_amount + &refunded_amount).with_scale(2);
            if settled_total != original_security_amount {
                return Err(BookingError::SettlementAmountMismatch {
                    original: original_security_amount,
                    deducted: deducted_amount,
                    refunded: refunded_amount,
                }
                .into());
            }

            let settled_at = input.settled_at.unwrap_or_else(|| laravel::now().timestamp());

            let settlement = create!(SecuritySettlement {
                booking: &booking,
                original_security_amount: &original_security_amount,
                deducted_amount: &deducted_amount,
                refunded_amount: &refunded_amount,
                deduction_reason: input.deduction_reason.clone(),
                refund_method: input.refund_method,
                settled_at,
            })
            .await?;

            update!(booking {
                status: BookingStatus::Completed,
            })
            .await?;

            Ok(SecuritySettlementResult { settlement, booking })
        })
        .await
    }

    pub async fn financial_summary(from: Date, to: Date) -> laravel::Result<FinancialSummaryReport> {
        if from > to {
            return Err(BookingError::InvalidDateRange.into());
        }

        let from_start = from.at(0, 0, 0, 0).in_tz("UTC")?.timestamp();
        let to_end_exclusive = to.checked_add(1.day())?.at(0, 0, 0, 0).in_tz("UTC")?.timestamp();

        let booking_deposits_total = BookingPayment::query()
            .filter(BookingPayment::payment_stage.eq(PaymentStage::BookingDeposit))
            .filter(BookingPayment::paid_at.ge(from_start))
            .filter(BookingPayment::paid_at.lt(to_end_exclusive))
            .sum::<Decimal>(BookingPayment::amount)
            .await?
            .unwrap_or_else(|| Decimal::from(0))
            .with_scale(2);

        let remaining_rent_total = BookingPayment::query()
            .filter(BookingPayment::payment_stage.eq(PaymentStage::RemainingRent))
            .filter(BookingPayment::paid_at.ge(from_start))
            .filter(BookingPayment::paid_at.lt(to_end_exclusive))
            .sum::<Decimal>(BookingPayment::amount)
            .await?
            .unwrap_or_else(|| Decimal::from(0))
            .with_scale(2);

        let net_rent_revenue = (&booking_deposits_total + &remaining_rent_total).with_scale(2);

        let unsettled_active_bookings = Booking::query()
            .filter(Booking::status.is_in([
                BookingStatus::Pending,
                BookingStatus::Confirmed,
                BookingStatus::CheckedIn,
            ]))
            .doesnt_have(Booking::security_settlement)
            .select_column(Booking::id);

        let held_security_custody = BookingPayment::query()
            .filter(BookingPayment::payment_stage.eq(PaymentStage::SecurityDeposit))
            .filter(BookingPayment::booking_id.is_in(unsettled_active_bookings))
            .filter(BookingPayment::paid_at.ge(from_start))
            .filter(BookingPayment::paid_at.lt(to_end_exclusive))
            .sum::<Decimal>(BookingPayment::amount)
            .await?
            .unwrap_or_else(|| Decimal::from(0))
            .with_scale(2);

        let total_refunded_security_deposits = SecuritySettlement::query()
            .filter(SecuritySettlement::settled_at.ge(from_start))
            .filter(SecuritySettlement::settled_at.lt(to_end_exclusive))
            .sum::<Decimal>(SecuritySettlement::refunded_amount)
            .await?
            .unwrap_or_else(|| Decimal::from(0))
            .with_scale(2);

        let total_damage_deductions = SecuritySettlement::query()
            .filter(SecuritySettlement::settled_at.ge(from_start))
            .filter(SecuritySettlement::settled_at.lt(to_end_exclusive))
            .sum::<Decimal>(SecuritySettlement::deducted_amount)
            .await?
            .unwrap_or_else(|| Decimal::from(0))
            .with_scale(2);

        Ok(FinancialSummaryReport {
            currency: "SAR",
            from,
            to,
            booking_deposits_total,
            remaining_rent_total,
            net_rent_revenue,
            held_security_custody,
            total_refunded_security_deposits,
            total_damage_deductions,
        })
    }

    async fn sum_rent_paid(booking_id: u64) -> laravel::Result<Decimal> {
        let total = BookingPayment::query()
            .filter(BookingPayment::booking_id.eq(booking_id))
            .filter(BookingPayment::payment_stage.is_in([PaymentStage::BookingDeposit, PaymentStage::RemainingRent]))
            .sum::<Decimal>(BookingPayment::amount)
            .await?
            .unwrap_or_else(|| Decimal::from(0));

        Ok(total.with_scale(2))
    }

    async fn sum_security_deposit_collected(booking_id: u64) -> laravel::Result<Decimal> {
        let total = BookingPayment::query()
            .filter(BookingPayment::booking_id.eq(booking_id))
            .filter(BookingPayment::payment_stage.eq(PaymentStage::SecurityDeposit))
            .sum::<Decimal>(BookingPayment::amount)
            .await?
            .unwrap_or_else(|| Decimal::from(0));

        Ok(total.with_scale(2))
    }

    async fn insert_payment(
        booking: &Booking,
        input: &RecordPayment,
        amount: &Decimal,
        paid_at: Timestamp,
    ) -> laravel::Result<BookingPayment> {
        if let Some(receipt_number) = &input.receipt_number {
            return match create!(BookingPayment {
                receipt_number,
                booking,
                payment_stage: input.payment_stage,
                amount,
                payment_method: input.payment_method,
                paid_at,
                notes: input.notes.clone(),
            })
            .await
            {
                Ok(payment) => Ok(payment),
                Err(error) if db::is_unique_violation(&error) => {
                    Err(BookingError::DuplicateReceiptNumber(receipt_number.clone()).into())
                }
                Err(error) => Err(error),
            };
        }

        let year = laravel::now().year();

        for attempt in 0..5 {
            let suffix = laravel::str::random(6).to_ascii_uppercase();
            let receipt_number = format!("RCP-{year}-{suffix}");

            match create!(BookingPayment {
                receipt_number,
                booking,
                payment_stage: input.payment_stage,
                amount,
                payment_method: input.payment_method,
                paid_at,
                notes: input.notes.clone(),
            })
            .await
            {
                Ok(payment) => return Ok(payment),
                Err(error) if db::is_unique_violation(&error) && attempt < 4 => continue,
                Err(error) => return Err(error),
            }
        }

        Err(laravel::Error::msg("failed to generate a unique receipt number"))
    }
}
