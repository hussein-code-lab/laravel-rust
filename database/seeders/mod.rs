mod resorts;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

pub use resorts::resorts;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    resorts().await?;

    Ok(())
}
