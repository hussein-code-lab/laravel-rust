use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::{Booking, BookingStatus, PaymentMethod, PaymentStage, Resort};
use crate::services::AvailabilityService;
use crate::support::BookingError;

#[derive(Debug, Clone)]
pub struct CreatePublicBooking {
    pub resort_id: u64,
    pub customer_name: String,
    pub customer_phone: String,
    pub check_in_date: Date,
    pub days_count: i32,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PublicBookingResult {
    pub booking: Booking,
    pub whatsapp_url: String,
}

#[derive(Debug, Serialize)]
pub struct TrackedResortInfo {
    pub name: String,
    pub slug: String,
    pub map_url: String,
    pub whatsapp_number: String,
}

#[derive(Debug, Serialize)]
pub struct TrackedSecuritySettlement {
    pub original_security_amount: Decimal,
    pub deducted_amount: Decimal,
    pub refunded_amount: Decimal,
    pub deduction_reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TrackedFinancialSummary {
    pub total_rent_amount: Decimal,
    pub total_rent_paid: Decimal,
    pub remaining_rent_due: Decimal,
    pub security_deposit_paid: Decimal,
    pub security_settlement: Option<TrackedSecuritySettlement>,
}

#[derive(Debug, Serialize)]
pub struct TrackedPaymentItem {
    pub receipt_number: String,
    pub payment_stage: PaymentStage,
    pub amount: Decimal,
    pub payment_method: PaymentMethod,
    pub paid_at: Timestamp,
}

#[derive(Debug, Serialize)]
pub struct TrackedBookingResult {
    pub booking_reference: String,
    pub status: BookingStatus,
    pub status_label: &'static str,
    pub check_in_date: Date,
    pub check_out_date: Date,
    pub days_count: i32,
    pub total_rent_amount: Decimal,
    pub resort: TrackedResortInfo,
    pub financial_summary: TrackedFinancialSummary,
    pub payments: Vec<TrackedPaymentItem>,
    pub whatsapp_url: String,
}

pub struct BookingService;

impl BookingService {
    pub async fn create_public_booking(input: CreatePublicBooking) -> laravel::Result<PublicBookingResult> {
        let resort = Resort::find_or_fail(input.resort_id).await?;

        if !resort.is_active {
            return Err(BookingError::ResortInactive.into());
        }

        let check_out_date = input
            .check_in_date
            .checked_add(i64::from(input.days_count).days())
            .context("invalid booking duration")?;

        AvailabilityService::ensure_available(resort.id, input.check_in_date, check_out_date, None).await?;

        let total_rent_amount = (&resort.price_per_day * Decimal::from(input.days_count))
            .round(2)
            .with_scale(2);

        let booking = Self::insert_with_unique_reference(&resort, &input, check_out_date, total_rent_amount).await?;

        let whatsapp_url = Self::build_whatsapp_url(&resort, &booking);

        Ok(PublicBookingResult { booking, whatsapp_url })
    }

    pub async fn track_public_booking(
        booking_reference: &str,
        customer_phone: &str,
    ) -> laravel::Result<TrackedBookingResult> {
        let normalized_ref = booking_reference.trim().to_ascii_uppercase();
        let normalized_phone = Self::clean_whatsapp_phone(customer_phone);

        let booking = Booking::query()
            .filter(Booking::booking_reference.eq(&normalized_ref))
            .with((Booking::resort, Booking::payments, Booking::security_settlement))
            .first()
            .await?;

        let Some(booking) = booking else {
            laravel::abort!(404, "لم يتم العثور على حجز مطابق للبيانات المدخلة");
        };

        if Self::clean_whatsapp_phone(&booking.customer_phone) != normalized_phone {
            laravel::abort!(404, "لم يتم العثور على حجز مطابق للبيانات المدخلة");
        }

        let mut total_rent_paid = Decimal::from(0);
        let mut security_deposit_paid = Decimal::from(0);
        let mut payments: Vec<TrackedPaymentItem> = booking
            .payments
            .iter()
            .map(|payment| {
                match payment.payment_stage {
                    PaymentStage::BookingDeposit | PaymentStage::RemainingRent => {
                        total_rent_paid = &total_rent_paid + &payment.amount;
                    }
                    PaymentStage::SecurityDeposit => {
                        security_deposit_paid = &security_deposit_paid + &payment.amount;
                    }
                }

                TrackedPaymentItem {
                    receipt_number: payment.receipt_number.clone(),
                    payment_stage: payment.payment_stage,
                    amount: payment.amount.with_scale(2),
                    payment_method: payment.payment_method,
                    paid_at: payment.paid_at,
                }
            })
            .collect();

        payments.sort_by_key(|item| item.paid_at);

        let total_rent_amount = booking.total_rent_amount.with_scale(2);
        let total_rent_paid = total_rent_paid.with_scale(2);
        let remaining_rent_due = (&total_rent_amount - &total_rent_paid)
            .max(Decimal::from(0))
            .with_scale(2);
        let security_deposit_paid = security_deposit_paid.with_scale(2);

        let security_settlement = booking
            .security_settlement
            .as_ref()
            .map(|settlement| TrackedSecuritySettlement {
                original_security_amount: settlement.original_security_amount.with_scale(2),
                deducted_amount: settlement.deducted_amount.with_scale(2),
                refunded_amount: settlement.refunded_amount.with_scale(2),
                deduction_reason: settlement.deduction_reason.clone(),
            });

        let resort = &*booking.resort;
        let whatsapp_url = Self::build_tracking_whatsapp_url(resort, &booking);

        Ok(TrackedBookingResult {
            booking_reference: booking.booking_reference,
            status: booking.status,
            status_label: Self::arabic_status_label(booking.status),
            check_in_date: booking.check_in_date,
            check_out_date: booking.check_out_date,
            days_count: booking.days_count,
            total_rent_amount: total_rent_amount.clone(),
            resort: TrackedResortInfo {
                name: resort.name.clone(),
                slug: resort.slug.clone(),
                map_url: resort.map_url.clone(),
                whatsapp_number: resort.whatsapp_number.clone(),
            },
            financial_summary: TrackedFinancialSummary {
                total_rent_amount,
                total_rent_paid,
                remaining_rent_due,
                security_deposit_paid,
                security_settlement,
            },
            payments,
            whatsapp_url,
        })
    }

    pub fn build_tracking_whatsapp_url(resort: &Resort, booking: &Booking) -> String {
        let clean_phone = Self::clean_whatsapp_phone(&resort.whatsapp_number);
        let message = format!(
            "السلام عليكم ورحمة الله وبركاته 🌿\n\
استفسار بخصوص حجزي في {}\n\
رقم الحجز: {}\n\
تاريخ الدخول: {} — الخروج: {}\n\
الحالة الحالية: {}",
            resort.name,
            booking.booking_reference,
            booking.check_in_date,
            booking.check_out_date,
            Self::arabic_status_label(booking.status),
        );

        format!("https://wa.me/{clean_phone}?text={}", Self::percent_encode(&message))
    }

    pub const fn arabic_status_label(status: BookingStatus) -> &'static str {
        match status {
            BookingStatus::Pending => "قيد الانتظار",
            BookingStatus::Confirmed => "مؤكد",
            BookingStatus::CheckedIn => "تم الدخول",
            BookingStatus::Completed => "مكتمل",
            BookingStatus::Cancelled => "ملغي",
        }
    }

    pub fn build_whatsapp_url(resort: &Resort, booking: &Booking) -> String {
        let clean_phone = Self::clean_whatsapp_phone(&resort.whatsapp_number);
        let message = Self::format_arabic_booking_message(resort, booking);
        let encoded = Self::percent_encode(&message);

        format!("https://wa.me/{clean_phone}?text={encoded}")
    }

    pub fn build_customer_confirmation_whatsapp_url(resort: &Resort, booking: &Booking) -> String {
        let clean_phone = Self::clean_whatsapp_phone(&booking.customer_phone);
        let message = format!(
            "أهلاً بك {} 🌟\n\
تم تأكيد حجزك بنجاح في {}.\n\
رقم الحجز: {}\n\
تاريخ الدخول: {}\n\
تاريخ الخروج: {} ({} يوم)\n\
إجمالي الإيجار: {} ريال سعودي\n\
موقع الاستراحة على خرائط قوقل:\n\
{}\n\
نتمنى لك إقامة سعيدة!",
            booking.customer_name,
            resort.name,
            booking.booking_reference,
            booking.check_in_date,
            booking.check_out_date,
            booking.days_count,
            booking.total_rent_amount,
            resort.map_url,
        );
        let encoded = Self::percent_encode(&message);

        format!("https://wa.me/{clean_phone}?text={encoded}")
    }

    pub fn clean_whatsapp_phone(phone: &str) -> String {
        let mut digits: String = phone.chars().filter(char::is_ascii_digit).collect();

        if let Some(stripped) = digits.strip_prefix("00") {
            digits = stripped.to_owned();
        }

        if digits.len() == 10 && digits.starts_with("05") {
            return format!("966{}", &digits[1..]);
        }

        if digits.len() == 9 && digits.starts_with('5') {
            return format!("966{digits}");
        }

        digits
    }

    fn format_arabic_booking_message(resort: &Resort, booking: &Booking) -> String {
        format!(
            "السلام عليكم ورحمة الله وبركاته 🌿\n\
طلب حجز جديد في {}\n\
الاسم: {}\n\
رقم الحجز: {}\n\
تاريخ الدخول: {}\n\
تاريخ الخروج: {} ({} يوم)\n\
إجمالي الإيجار: {} ريال سعودي\n\
موقع الاستراحة:\n\
{}\n\
أرغب في إتمام تأكيد الحجز وسداد العربون.",
            resort.name,
            booking.customer_name,
            booking.booking_reference,
            booking.check_in_date,
            booking.check_out_date,
            booking.days_count,
            booking.total_rent_amount,
            resort.map_url,
        )
    }

    async fn insert_with_unique_reference(
        resort: &Resort,
        input: &CreatePublicBooking,
        check_out_date: Date,
        total_rent_amount: Decimal,
    ) -> laravel::Result<Booking> {
        let year = input.check_in_date.year();

        for attempt in 0..5 {
            let suffix = laravel::str::random(4).to_ascii_uppercase();
            let booking_reference = format!("BK-{year}-{suffix}");

            let result = create!(Booking {
                booking_reference,
                resort: resort,
                customer_name: &input.customer_name,
                customer_phone: &input.customer_phone,
                check_in_date: input.check_in_date,
                days_count: input.days_count,
                check_out_date,
                total_rent_amount: &total_rent_amount,
                status: BookingStatus::Pending,
                notes: input.notes.clone(),
            })
            .await;

            match result {
                Ok(booking) => return Ok(booking),
                Err(error) if db::is_unique_violation(&error) && attempt < 4 => continue,
                Err(error) => return Err(error),
            }
        }

        Err(laravel::Error::msg("failed to generate a unique booking reference"))
    }

    fn percent_encode(input: &str) -> String {
        let mut encoded = String::with_capacity(input.len() * 3);

        for byte in input.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                encoded.push(char::from(byte));
            } else {
                use std::fmt::Write;
                let _ = write!(encoded, "%{byte:02X}");
            }
        }

        encoded
    }
}
