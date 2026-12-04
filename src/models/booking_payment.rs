use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Booking;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStage {
    BookingDeposit,
    SecurityDeposit,
    RemainingRent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    PaymentLink,
    BankTransfer,
    Cash,
}

#[model]
pub struct BookingPayment {
    pub id: u64,
    pub receipt_number: String,
    pub booking_id: u64,
    pub payment_stage: PaymentStage,
    pub amount: Decimal,
    pub payment_method: PaymentMethod,
    pub paid_at: Timestamp,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub booking: BelongsTo<Booking>,
}

#[factory(BookingPayment)]
pub struct BookingPaymentFactory;

impl BookingPaymentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<BookingPayment> {
        let receipt_number = format!("RCP-2026-{:06}", fake.unique().number(100000..999999));

        create!(BookingPayment {
            receipt_number,
            booking: Booking::factory(),
            payment_stage: PaymentStage::BookingDeposit,
            amount: Decimal::from(500),
            payment_method: PaymentMethod::BankTransfer,
            paid_at: laravel::now(),
        })
    }
}
