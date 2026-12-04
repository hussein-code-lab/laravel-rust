mod resorts;
mod seed_images;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

pub use resorts::resorts;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    User::update_or_create(
        User::email.eq("admin@resorts.sa"),
        create!(User {
            name: "مدير المنصة",
            email_verified_at: laravel::now(),
            is_admin: true,
            password: "Password123!",
            ..
        }),
    )
    .await?;

    resorts().await?;

    Ok(())
}
