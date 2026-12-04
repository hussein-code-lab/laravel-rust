use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::Enum;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Booking;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RefundMethod {
    Cash,
    BankTransfer,
}

#[model]
pub struct SecuritySettlement {
    pub id: u64,
    pub booking_id: u64,
    pub original_security_amount: Decimal,
    #[default]
    pub deducted_amount: Decimal,
    pub refunded_amount: Decimal,
    pub deduction_reason: Option<String>,
    pub refund_method: RefundMethod,
    pub settled_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub booking: BelongsTo<Booking>,
}

#[factory(SecuritySettlement)]
pub struct SecuritySettlementFactory;

impl SecuritySettlementFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<SecuritySettlement> {
        create!(SecuritySettlement {
            booking: Booking::factory().completed(),
            original_security_amount: Decimal::from(1000),
            deducted_amount: Decimal::from(0),
            refunded_amount: Decimal::from(1000),
            refund_method: RefundMethod::BankTransfer,
            settled_at: laravel::now(),
        })
    }
}
