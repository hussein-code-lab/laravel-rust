use laravel::db::{self, Condition};
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::Booking;

#[model]
pub struct Resort {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub price_per_day: Decimal,
    pub map_url: String,
    pub whatsapp_number: String,
    pub snapchat_url: Option<String>,
    pub tiktok_url: Option<String>,
    #[default]
    pub features: db::Json<Vec<String>>,
    #[default]
    pub images: db::Json<Vec<String>>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub bookings: HasMany<Booking>,
}

impl Resort {
    pub fn active() -> Condition {
        Resort::is_active.eq(true)
    }
}

#[factory(Resort)]
pub struct ResortFactory;

impl ResortFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Resort> {
        let slug = format!("resort-{}", fake.unique().number(1000..999999));

        create!(Resort {
            name: format!("استراحة {}", fake.name()),
            slug,
            description: "استراحة فاخرة مجهزة بالكامل للعائلات والمناسبات في الرياض.",
            price_per_day: Decimal::from(1500),
            map_url: "https://maps.google.com/?q=24.7136,46.6753",
            whatsapp_number: "966501234567",
            features: db::Json(vec![
                "مسبح خاص بحاجز أمان".to_owned(),
                "مجلس رجال ونساء منفصل".to_owned(),
                "مسطحات خضراء وجلسات خارجية".to_owned(),
            ]),
            images: db::Json(vec![
                "https://cdn.example.sa/resorts/default-1.jpg".to_owned(),
            ]),
            is_active: true,
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|resort, _| resort.is_active(false))
    }
}
