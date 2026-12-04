use laravel::db::{self, seeder};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;

use crate::models::{
    Booking, BookingPayment, BookingStatus, PaymentMethod, PaymentStage, RefundMethod, Resort, SecuritySettlement,
};

#[seeder]
pub async fn resorts() -> laravel::Result<()> {
    let diriyah = create!(Resort {
        name: "شاليه ومنتجع الدرعية الملكي",
        slug: "al-diriyah-royal-lounge",
        description: "منتجع عائلي فاخر في قلب الدرعية يتميز بتصميم نجدي عصري ومسبح مدفأ ومجالس منفصلة مع مسطحات خضراء واسعة.",
        price_per_day: Decimal::from(1800),
        map_url: "https://maps.google.com/?q=24.7346,46.5754",
        whatsapp_number: "966501112233",
        snapchat_url: Some("https://snapchat.com/add/diriyah_royal".to_owned()),
        tiktok_url: Some("https://tiktok.com/@diriyah_royal".to_owned()),
        features: db::Json(vec![
            "مسبح خاص مدفأ بحاجز أمان للأطفال".to_owned(),
            "مجلس رجال ومجلس نساء منفصلين".to_owned(),
            "مسطحات خضراء وجلسات خارجية فاخرة".to_owned(),
            "مطبخ مجهز بالكامل ومنطقة شواء".to_owned(),
            "مواقف سيارات خاصة مظللة".to_owned(),
        ]),
        images: db::Json(vec![
            "https://cdn.example.sa/resorts/diriyah-pool.jpg".to_owned(),
            "https://cdn.example.sa/resorts/diriyah-majlis.jpg".to_owned(),
            "https://cdn.example.sa/resorts/diriyah-garden.jpg".to_owned(),
        ]),
        is_active: true,
    })
    .await?;

    let ammariyah = create!(Resort {
        name: "استراحة العمارية الفاخرة",
        slug: "al-ammariyah-luxury-istiraha",
        description: "استراحة رحبة في العمارية مجهزة ببيت شعر ملكي ومسبح بخصوصية تامة وملعب رياضي ومرافق متكاملة للعائلات.",
        price_per_day: Decimal::from(1250),
        map_url: "https://maps.google.com/?q=24.8152,46.4478",
        whatsapp_number: "966554443322",
        snapchat_url: Some("https://snapchat.com/add/ammariyah_lounge".to_owned()),
        tiktok_url: None::<String>,
        features: db::Json(vec![
            "مسبح عائلي مغلق بخصوصية تامة".to_owned(),
            "بيت شعر ملكي ومشب نار".to_owned(),
            "ملعب كرة قدم وطائرة".to_owned(),
            "ألعاب أطفال مائية".to_owned(),
            "إنترنت فايبر عالي السرعة".to_owned(),
        ]),
        images: db::Json(vec![
            "https://cdn.example.sa/resorts/ammariyah-exterior.jpg".to_owned(),
            "https://cdn.example.sa/resorts/ammariyah-tent.jpg".to_owned(),
        ]),
        is_active: true,
    })
    .await?;

    let today = laravel::time::today();
    let now = laravel::now().timestamp();

    // 1. Pending booking (does not block dates yet; ready to confirm or pay booking_deposit)
    let pending_in = today.plus(10.days());
    create!(Booking {
        booking_reference: "BK-2026-P101",
        resort: &diriyah,
        customer_name: "عبدالله بن فهد العتيبي",
        customer_phone: "0508881122",
        check_in_date: pending_in,
        days_count: 2_i32,
        check_out_date: pending_in.plus(2.days()),
        total_rent_amount: Decimal::from(3600),
        status: BookingStatus::Pending,
        notes: Some("طلب حجز عائلي لعطلة نهاية الأسبوع".to_owned()),
    })
    .await?;

    // 2. Confirmed booking with all 3 payment stages collected (security deposit held in custody)
    let confirmed_in = today.plus(3.days());
    let confirmed_booking = create!(Booking {
        booking_reference: "BK-2026-C202",
        resort: &diriyah,
        customer_name: "سلمان بن عبدالعزيز القحطاني",
        customer_phone: "0552223344",
        check_in_date: confirmed_in,
        days_count: 2_i32,
        check_out_date: confirmed_in.plus(2.days()),
        total_rent_amount: Decimal::from(3600),
        status: BookingStatus::Confirmed,
        notes: Some("تم استلام كامل الإيجار والتأمين المسترد".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-2026-C202-01",
        booking: &confirmed_booking,
        payment_stage: PaymentStage::BookingDeposit,
        amount: Decimal::from(1000),
        payment_method: PaymentMethod::BankTransfer,
        paid_at: now.minus(2.days()),
        notes: Some("عربون تأكيد الحجز - تحويل الراجحي".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-2026-C202-02",
        booking: &confirmed_booking,
        payment_stage: PaymentStage::RemainingRent,
        amount: Decimal::from(2600),
        payment_method: PaymentMethod::PaymentLink,
        paid_at: now.minus(1.day()),
        notes: Some("باقي مبلغ الإيجار عبر رابط الدفع".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-2026-C202-03",
        booking: &confirmed_booking,
        payment_stage: PaymentStage::SecurityDeposit,
        amount: Decimal::from(1000),
        payment_method: PaymentMethod::Cash,
        paid_at: now.minus(1.day()),
        notes: Some("تأمين مسترد (عهدة لدى الإدارة)".to_owned()),
    })
    .await?;

    // 3. Confirmed booking with booking deposit only (ready to record remaining_rent & security_deposit)
    let partial_in = today.plus(5.days());
    let partial_booking = create!(Booking {
        booking_reference: "BK-2026-C404",
        resort: &ammariyah,
        customer_name: "نورة بنت خالد الدوسري",
        customer_phone: "0543334455",
        check_in_date: partial_in,
        days_count: 1_i32,
        check_out_date: partial_in.plus(1.day()),
        total_rent_amount: Decimal::from(1250),
        status: BookingStatus::Confirmed,
        notes: Some("متبقي الإيجار والتأمين عند الدخول".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-2026-C404-01",
        booking: &partial_booking,
        payment_stage: PaymentStage::BookingDeposit,
        amount: Decimal::from(500),
        payment_method: PaymentMethod::PaymentLink,
        paid_at: now.minus(1.day()),
        notes: Some("عربون تأكيد الحجز".to_owned()),
    })
    .await?;

    // 4. Completed booking with settled security deposit (150 SAR damage deduction, 850 SAR refunded)
    let completed_in = today.minus(5.days());
    let completed_booking = create!(Booking {
        booking_reference: "BK-2026-D303",
        resort: &ammariyah,
        customer_name: "محمد بن سعود الشمري",
        customer_phone: "0567778899",
        check_in_date: completed_in,
        days_count: 2_i32,
        check_out_date: completed_in.plus(2.days()),
        total_rent_amount: Decimal::from(2500),
        status: BookingStatus::Completed,
        notes: Some("تم تسليم الاستراحة وتسوية التأمين".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-2026-D303-01",
        booking: &completed_booking,
        payment_stage: PaymentStage::BookingDeposit,
        amount: Decimal::from(750),
        payment_method: PaymentMethod::PaymentLink,
        paid_at: now.minus(7.days()),
        notes: Some("عربون تأكيد الحجز".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-2026-D303-02",
        booking: &completed_booking,
        payment_stage: PaymentStage::RemainingRent,
        amount: Decimal::from(1750),
        payment_method: PaymentMethod::BankTransfer,
        paid_at: now.minus(5.days()),
        notes: Some("باقي مبلغ الإيجار".to_owned()),
    })
    .await?;

    create!(BookingPayment {
        receipt_number: "RCP-2026-D303-03",
        booking: &completed_booking,
        payment_stage: PaymentStage::SecurityDeposit,
        amount: Decimal::from(1000),
        payment_method: PaymentMethod::BankTransfer,
        paid_at: now.minus(5.days()),
        notes: Some("تأمين مسترد".to_owned()),
    })
    .await?;

    create!(SecuritySettlement {
        booking: &completed_booking,
        original_security_amount: Decimal::from(1000),
        deducted_amount: Decimal::from(150),
        refunded_amount: Decimal::from(850),
        deduction_reason: Some("تلف طاولة الجلسة الخارجية".to_owned()),
        refund_method: RefundMethod::BankTransfer,
        settled_at: now.minus(3.days()),
    })
    .await?;

    Ok(())
}
