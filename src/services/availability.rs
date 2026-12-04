use std::collections::BTreeSet;

use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::{Booking, Resort};
use crate::support::BookingError;

#[derive(Debug, Serialize)]
pub struct BlockedDateRange {
    pub booking_id: u64,
    pub booking_reference: String,
    pub check_in_date: Date,
    pub check_out_date: Date,
}

#[derive(Debug, Serialize)]
pub struct MonthlyAvailability {
    pub resort_id: u64,
    pub month: String,
    pub unavailable_dates: Vec<Date>,
    pub blocked_ranges: Vec<BlockedDateRange>,
}

pub struct AvailabilityService;

impl AvailabilityService {
    /// Checks whether `[check_in, check_out)` overlaps any blocking (`confirmed` or `checked_in`) booking.
    pub async fn has_conflict(
        resort_id: u64,
        check_in: Date,
        check_out: Date,
        exclude_booking_id: Option<u64>,
    ) -> laravel::Result<bool> {
        Booking::query()
            .filter(Booking::resort_id.eq(resort_id))
            .filter(Booking::blocking())
            .filter(Booking::overlapping(check_in, check_out))
            .when_some(exclude_booking_id, |query, booking_id| {
                query.filter(Booking::id.ne(booking_id))
            })
            .exists()
            .await
    }

    pub async fn ensure_available(
        resort_id: u64,
        check_in: Date,
        check_out: Date,
        exclude_booking_id: Option<u64>,
    ) -> laravel::Result<()> {
        if Self::has_conflict(resort_id, check_in, check_out, exclude_booking_id).await? {
            return Err(BookingError::DateConflict { check_in, check_out }.into());
        }

        Ok(())
    }

    pub async fn unavailable_dates_for_month(resort_id: u64, month: &str) -> laravel::Result<MonthlyAvailability> {
        let (year, month_num) = Self::parse_month(month)?;
        let month_start = Date::new(year, month_num, 1).map_err(|_| BookingError::InvalidMonthFormat)?;
        let next_month_start = month_start
            .last_of_month()
            .checked_add(1.day())
            .map_err(|_| BookingError::InvalidMonthFormat)?;

        Resort::find_or_fail(resort_id).await?;

        let bookings = Booking::query()
            .filter(Booking::resort_id.eq(resort_id))
            .filter(Booking::blocking())
            .filter(Booking::overlapping(month_start, next_month_start))
            .order_by(Booking::check_in_date)
            .order_by(Booking::id)
            .get()
            .await?;

        let mut unavailable = BTreeSet::new();
        let mut blocked_ranges = Vec::with_capacity(bookings.len());

        for booking in bookings {
            let mut day = booking.check_in_date.max(month_start);
            let end = booking.check_out_date.min(next_month_start);

            while day < end {
                unavailable.insert(day);
                day = day.plus(1.day());
            }

            blocked_ranges.push(BlockedDateRange {
                booking_id: booking.id,
                booking_reference: booking.booking_reference,
                check_in_date: booking.check_in_date,
                check_out_date: booking.check_out_date,
            });
        }

        Ok(MonthlyAvailability {
            resort_id,
            month: format!("{year:04}-{month_num:02}"),
            unavailable_dates: unavailable.into_iter().collect(),
            blocked_ranges,
        })
    }

    pub fn parse_month(month: &str) -> laravel::Result<(i16, i8)> {
        let Some((year_part, month_part)) = month.split_once('-') else {
            return Err(BookingError::InvalidMonthFormat.into());
        };

        if year_part.len() != 4 || month_part.len() != 2 {
            return Err(BookingError::InvalidMonthFormat.into());
        }

        let year: i16 = year_part.parse().map_err(|_| BookingError::InvalidMonthFormat)?;
        let month_num: i8 = month_part.parse().map_err(|_| BookingError::InvalidMonthFormat)?;

        if !(1..=12).contains(&month_num) {
            return Err(BookingError::InvalidMonthFormat.into());
        }

        Ok((year, month_num))
    }
}
