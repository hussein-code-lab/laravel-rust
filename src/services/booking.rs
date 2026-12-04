use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::{Booking, BookingStatus, Resort};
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
