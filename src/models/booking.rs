use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::Enum;
use laravel::time::civil::Date;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{BookingPayment, Resort, SecuritySettlement};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BookingStatus {
    Pending,
    Confirmed,
    CheckedIn,
    Completed,
    Cancelled,
}

impl BookingStatus {
    pub const fn blocks_availability(self) -> bool {
        matches!(self, Self::Confirmed | Self::CheckedIn)
    }

    pub const fn blocking_statuses() -> [Self; 2] {
        [Self::Confirmed, Self::CheckedIn]
    }
}

#[model]
pub struct Booking {
    pub id: u64,
    pub booking_reference: String,
    pub resort_id: u64,
    pub customer_name: String,
    pub customer_phone: String,
    pub check_in_date: Date,
    pub days_count: i32,
    pub check_out_date: Date,
    pub total_rent_amount: Decimal,
    #[default]
    pub status: BookingStatus,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub resort: BelongsTo<Resort>,
    #[has_many]
    pub payments: HasMany<BookingPayment>,
    #[has_one]
    pub security_settlement: HasOne<Option<SecuritySettlement>>,
}

impl Booking {
    pub fn blocking() -> Condition {
        Booking::status.is_in(BookingStatus::blocking_statuses())
    }

    pub fn overlapping(check_in: Date, check_out: Date) -> Condition {
        Booking::check_in_date.lt(check_out) & Booking::check_out_date.gt(check_in)
    }
}

#[factory(Booking)]
pub struct BookingFactory;

impl BookingFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Booking> {
        let check_in_date = laravel::time::today().plus(7.days());
        let days_count = 2_i32;
        let check_out_date = check_in_date.plus(i64::from(days_count).days());
        let reference = format!(
            "BK-{}-{:04}",
            check_in_date.year(),
            fake.unique().number(1000..9999)
        );

        create!(Booking {
            booking_reference: reference,
            resort: Resort::factory(),
            customer_name: fake.name(),
            customer_phone: "0501234567",
            check_in_date,
            days_count,
            check_out_date,
            total_rent_amount: Decimal::from(3000),
            status: BookingStatus::Pending,
        })
    }

    pub fn confirmed(self) -> Self {
        self.state(|booking, _| booking.status(BookingStatus::Confirmed))
    }

    pub fn checked_in(self) -> Self {
        self.state(|booking, _| booking.status(BookingStatus::CheckedIn))
    }

    pub fn completed(self) -> Self {
        self.state(|booking, _| booking.status(BookingStatus::Completed))
    }

    pub fn cancelled(self) -> Self {
        self.state(|booking, _| booking.status(BookingStatus::Cancelled))
    }
}
