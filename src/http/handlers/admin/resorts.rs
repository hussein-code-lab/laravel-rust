use laravel::db;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::models::Resort;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateResort {
    #[validate(required, min_length(2), max_length(180))]
    pub name: Sometimes<String>,
    #[validate(required, max_length(2000))]
    pub description: Sometimes<String>,
    #[validate(required, min_value(0))]
    pub price_per_day: Sometimes<Decimal>,
    #[validate(required, url("http", "https"), max_length(500))]
    pub map_url: Sometimes<String>,
    #[validate(required, min_length(9), max_length(25))]
    pub whatsapp_number: Sometimes<String>,
    #[validate(url("http", "https"), max_length(500))]
    pub snapchat_url: Sometimes<Option<String>>,
    #[validate(url("http", "https"), max_length(500))]
    pub tiktok_url: Sometimes<Option<String>>,
    #[validate(max_items(30), each(required, max_length(120)))]
    pub features: Sometimes<Vec<String>>,
    #[validate(max_items(20), each(required, url("http", "https"), max_length(500)))]
    pub images: Sometimes<Vec<String>>,
    pub is_active: Sometimes<bool>,
}

pub async fn index() -> laravel::Result<Json<Vec<Resort>>> {
    let resorts = Resort::query().order_by(Resort::id).get().await?;

    Ok(Json(resorts))
}

pub async fn update(mut resort: Resort, Valid(input): Valid<UpdateResort>) -> laravel::Result<Json<Resort>> {
    let mut builder = resort.update();

    if let Some(name) = input.name.present() {
        builder = builder.name(name);
    }
    if let Some(description) = input.description.present() {
        builder = builder.description(description);
    }
    if let Some(price_per_day) = input.price_per_day.present() {
        builder = builder.price_per_day(price_per_day.round(2).with_scale(2));
    }
    if let Some(map_url) = input.map_url.present() {
        builder = builder.map_url(map_url);
    }
    if let Some(whatsapp_number) = input.whatsapp_number.present() {
        builder = builder.whatsapp_number(whatsapp_number);
    }
    if let Some(snapchat_url) = input.snapchat_url.present() {
        builder = builder.snapchat_url(snapchat_url.clone());
    }
    if let Some(tiktok_url) = input.tiktok_url.present() {
        builder = builder.tiktok_url(tiktok_url.clone());
    }
    if let Some(features) = input.features.present() {
        builder = builder.features(db::Json(features.clone()));
    }
    if let Some(images) = input.images.present() {
        builder = builder.images(db::Json(images.clone()));
    }
    if let Some(is_active) = input.is_active.present() {
        builder = builder.is_active(*is_active);
    }

    builder.await?;

    Ok(Json(resort))
}
