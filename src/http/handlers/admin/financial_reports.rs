use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::services::{FinancialSummaryReport, PaymentAndSettlementService};

#[laravel::query]
pub struct FinancialReportQuery {
    pub from: Date,
    pub to: Date,
}

pub async fn show(Query(query): Query<FinancialReportQuery>) -> laravel::Result<Json<FinancialSummaryReport>> {
    let report = PaymentAndSettlementService::financial_summary(query.from, query.to).await?;

    Ok(Json(report))
}
