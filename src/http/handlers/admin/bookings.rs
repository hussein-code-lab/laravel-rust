use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::models::{Booking, BookingStatus};

#[laravel::query]
pub struct BookingFilters {
    pub status: Option<BookingStatus>,
    pub resort_id: Option<u64>,
    pub search: Option<String>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

pub async fn index(Query(filters): Query<BookingFilters>) -> laravel::Result<Json<Vec<Booking>>> {
    let search = filters.search.as_deref().map(str::trim).filter(|term| !term.is_empty());

    let bookings = Booking::query()
        .with((Booking::resort, Booking::payments, Booking::security_settlement))
        .when_some(filters.status, |query, status| query.filter(Booking::status.eq(status)))
        .when_some(filters.resort_id, |query, resort_id| {
            query.filter(Booking::resort_id.eq(resort_id))
        })
        .when_some(search, |query, term| {
            query.filter(
                Booking::customer_name.contains(term)
                    | Booking::customer_phone.contains(term)
                    | Booking::booking_reference.contains(term),
            )
        })
        .when_some(filters.from, |query, from| {
            query.filter(Booking::check_out_date.gt(from))
        })
        .when_some(filters.to, |query, to| query.filter(Booking::check_in_date.le(to)))
        .order_by(Booking::check_in_date.desc())
        .order_by(Booking::id.desc())
        .get()
        .await?;

    Ok(Json(bookings))
}
