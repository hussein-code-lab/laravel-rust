use laravel::db::{self, seeder};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;

use crate::models::{
    Booking, BookingPayment, BookingStatus, PaymentMethod, PaymentStage, RefundMethod, Resort, SecuritySettlement,
};

#[seeder]
pub async fn resorts() -> laravel::Result<()> {
    super::seed_images::ensure_seed_images().await?;

    let diriyah = Resort::update_or_create(
        Resort::slug.eq("al-diriyah-royal-resort"),
        create!(Resort {
            name: "منتجع وشاليهات الدرعية الملكي",
            description: "منتجع فاخر في قلب الدرعية يجمع بين الطراز النجدي الأصيل والخصوصية التامة، يضم مسبحاً خارجياً مدفأً، مجلساً ملكياً يتسع لـ 30 ضيفاً، ومسطحات خضراء واسعة مع منطقة شواء متكاملة.",
            price_per_day: Decimal::from(2200),
            map_url: "https://maps.google.com/?q=24.7346,46.5754",
            whatsapp_number: "966500001111",
            snapchat_url: Some("https://snapchat.com/add/diriyah_royal".to_owned()),
            tiktok_url: Some("https://tiktok.com/@diriyah_royal".to_owned()),
            features: db::Json(vec![
                "مسبح خاص مدفأ".to_owned(),
                "مجلس ملكي 30 ضيف".to_owned(),
                "مسطحات خضراء".to_owned(),
                "ركن شواء متكامل".to_owned(),
                "إنترنت فاي فاي سريع".to_owned(),
                "مواقف سيارات خاصة".to_owned(),
                "نظام صوتي متكامل".to_owned(),
                "خصوصية تامة".to_owned(),
            ]),
            images: db::Json(vec![
                "/uploads/resorts/seed/diriyah-pool.png".to_owned(),
                "/uploads/resorts/seed/diriyah-majlis.png".to_owned(),
                "/uploads/resorts/seed/diriyah-evening.png".to_owned(),
            ]),
            is_active: true,
            ..
        }),
    )
    .await?;

    let ammariya = Resort::update_or_create(
        Resort::slug.eq("al-ammariya-premium-lounge"),
        create!(Resort {
            name: "استراحة العمارية بريميوم",
            description: "استراحة عصرية هادئة في العمارية بإطلالة جبلية مميزة، مثالية للتجمعات العائلية والمناسبات الخاصة، مزودة بصالة زجاجية مطلة على المسبح وجلسات نار خارجية.",
            price_per_day: Decimal::from(1450),
            map_url: "https://maps.google.com/?q=24.8152,46.4478",
            whatsapp_number: "966500002222",
            snapchat_url: Some("https://snapchat.com/add/ammariya_premium".to_owned()),
            tiktok_url: Some("https://tiktok.com/@ammariya_premium".to_owned()),
            features: db::Json(vec![
                "إطلالة جبلية".to_owned(),
                "صالة زجاجية مكيفة".to_owned(),
                "جلسة نار خارجية".to_owned(),
                "مسبح متدرج".to_owned(),
                "مطبخ تحضيري متكامل".to_owned(),
                "ألعاب أطفال".to_owned(),
                "بوابة إلكترونية".to_owned(),
            ]),
            images: db::Json(vec![
                "/uploads/resorts/seed/ammariya-pool.png".to_owned(),
                "/uploads/resorts/seed/ammariya-lounge.png".to_owned(),
                "/uploads/resorts/seed/ammariya-firepit.png".to_owned(),
            ]),
            is_active: true,
            ..
        }),
    )
    .await?;

    let obhur = Resort::update_or_create(
        Resort::slug.eq("obhur-golden-chalet"),
        create!(Resort {
            name: "شاليه أبحر الذهبي — جدة",
            description: "شاليه فاخر في أبحر الشمالية بجدة بتصميم ساحلي راقٍ، يضم مسبحاً بانورامياً، تراساً علوياً للجلسات المسائية، وجناحاً رئيسياً بإطلالة مباشرة على الحديقة.",
            price_per_day: Decimal::from(1850),
            map_url: "https://maps.google.com/?q=21.7458,39.0938",
            whatsapp_number: "966500003333",
            snapchat_url: Some("https://snapchat.com/add/obhur_golden".to_owned()),
            tiktok_url: Some("https://tiktok.com/@obhur_golden".to_owned()),
            features: db::Json(vec![
                "تصميم ساحلي حديث".to_owned(),
                "مسبح بانورامي".to_owned(),
                "تراس مسائي".to_owned(),
                "جناح نوم رئيسي".to_owned(),
                "شاشة سينما خارجية".to_owned(),
                "خدمة ضيافة اختيارية".to_owned(),
                "مواقف مظللة".to_owned(),
            ]),
            images: db::Json(vec![
                "/uploads/resorts/seed/obhur-pool.png".to_owned(),
                "/uploads/resorts/seed/obhur-terrace.png".to_owned(),
                "/uploads/resorts/seed/obhur-suite.png".to_owned(),
            ]),
            is_active: true,
            ..
        }),
    )
    .await?;

    let today = laravel::time::today();
    let now = laravel::now().timestamp();

    // 1. Pending booking (does not lock dates until confirmed)
    let bk1_in = today.plus(10.days());
    Booking::update_or_create(
        Booking::booking_reference.eq("BK-2026-1001"),
        create!(Booking {
            resort: &diriyah,
            customer_name: "فهد بن عبدالعزيز العتيبي",
            customer_phone: "0551112233",
            check_in_date: bk1_in,
            days_count: 2_i32,
            check_out_date: bk1_in.plus(2.days()),
            total_rent_amount: Decimal::from(4400),
            status: BookingStatus::Pending,
            notes: Some("طلب حجز بانتظار تأكيد العربون".to_owned()),
            ..
        }),
    )
    .await?;

    // 2. Confirmed booking with partial rent (1000 deposit) + 500 SAR security custody
    let bk2_in = today.plus(3.days());
    let bk2 = Booking::update_or_create(
        Booking::booking_reference.eq("BK-2026-1002"),
        create!(Booking {
            resort: &diriyah,
            customer_name: "سلطان بن محمد القحطاني",
            customer_phone: "0552223344",
            check_in_date: bk2_in,
            days_count: 2_i32,
            check_out_date: bk2_in.plus(2.days()),
            total_rent_amount: Decimal::from(4400),
            status: BookingStatus::Confirmed,
            notes: Some("تم استلام العربون والتأمين المسترد، المتبقي 3400 ريال عند الدخول".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1002-01"),
        create!(BookingPayment {
            booking: &bk2,
            payment_stage: PaymentStage::BookingDeposit,
            amount: Decimal::from(1000),
            payment_method: PaymentMethod::BankTransfer,
            paid_at: now.minus(2.hours()),
            notes: Some("عربون تأكيد الحجز - تحويل بنكي".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1002-02"),
        create!(BookingPayment {
            booking: &bk2,
            payment_stage: PaymentStage::SecurityDeposit,
            amount: Decimal::from(500),
            payment_method: PaymentMethod::BankTransfer,
            paid_at: now.minus(1.hour()),
            notes: Some("تأمين مسترد (عهدة)".to_owned()),
            ..
        }),
    )
    .await?;

    // 3. Checked-in booking with full rent paid + 500 SAR security deposit held in custody
    let bk3_in = today;
    let bk3 = Booking::update_or_create(
        Booking::booking_reference.eq("BK-2026-1003"),
        create!(Booking {
            resort: &obhur,
            customer_name: "عبدالله بن ناصر الدوسري",
            customer_phone: "0553334455",
            check_in_date: bk3_in,
            days_count: 2_i32,
            check_out_date: bk3_in.plus(2.days()),
            total_rent_amount: Decimal::from(3700),
            status: BookingStatus::CheckedIn,
            notes: Some("تم تسجيل الدخول واستلام كامل الإيجار والتأمين المسترد".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1003-01"),
        create!(BookingPayment {
            booking: &bk3,
            payment_stage: PaymentStage::BookingDeposit,
            amount: Decimal::from(1000),
            payment_method: PaymentMethod::PaymentLink,
            paid_at: now.minus(3.hours()),
            notes: Some("عربون تأكيد الحجز".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1003-02"),
        create!(BookingPayment {
            booking: &bk3,
            payment_stage: PaymentStage::RemainingRent,
            amount: Decimal::from(2700),
            payment_method: PaymentMethod::BankTransfer,
            paid_at: now.minus(1.hour()),
            notes: Some("باقي مبلغ الإيجار عند الدخول".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1003-03"),
        create!(BookingPayment {
            booking: &bk3,
            payment_stage: PaymentStage::SecurityDeposit,
            amount: Decimal::from(500),
            payment_method: PaymentMethod::Cash,
            paid_at: now.minus(1.hour()),
            notes: Some("تأمين مسترد (عهدة لدى الإدارة)".to_owned()),
            ..
        }),
    )
    .await?;

    // 4. Completed booking with settled security deposit (500 original, 100 deduction, 400 refunded)
    let bk4_in = today.minus(5.days());
    let bk4 = Booking::update_or_create(
        Booking::booking_reference.eq("BK-2026-1004"),
        create!(Booking {
            resort: &obhur,
            customer_name: "طارق بن سعد الغامدي",
            customer_phone: "0554445566",
            check_in_date: bk4_in,
            days_count: 2_i32,
            check_out_date: bk4_in.plus(2.days()),
            total_rent_amount: Decimal::from(3700),
            status: BookingStatus::Completed,
            notes: Some("إقامة مكتملة وتمت تصفية التأمين عند المغادرة".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1004-01"),
        create!(BookingPayment {
            booking: &bk4,
            payment_stage: PaymentStage::BookingDeposit,
            amount: Decimal::from(1000),
            payment_method: PaymentMethod::PaymentLink,
            paid_at: now.minus(4.hours()),
            notes: Some("عربون تأكيد الحجز".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1004-02"),
        create!(BookingPayment {
            booking: &bk4,
            payment_stage: PaymentStage::RemainingRent,
            amount: Decimal::from(2700),
            payment_method: PaymentMethod::BankTransfer,
            paid_at: now.minus(3.hours()),
            notes: Some("باقي مبلغ الإيجار".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1004-03"),
        create!(BookingPayment {
            booking: &bk4,
            payment_stage: PaymentStage::SecurityDeposit,
            amount: Decimal::from(500),
            payment_method: PaymentMethod::BankTransfer,
            paid_at: now.minus(3.hours()),
            notes: Some("تأمين مسترد".to_owned()),
            ..
        }),
    )
    .await?;

    SecuritySettlement::update_or_create(
        SecuritySettlement::booking_id.eq(bk4.id),
        create!(SecuritySettlement {
            original_security_amount: Decimal::from(500),
            deducted_amount: Decimal::from(100),
            refunded_amount: Decimal::from(400),
            deduction_reason: Some("تلف إضاءة الجلسة الخارجية".to_owned()),
            refund_method: RefundMethod::BankTransfer,
            settled_at: now.minus(1.hour()),
            ..
        }),
    )
    .await?;

    // 5. Confirmed booking for Al-Ammariya Premium Lounge (725 SAR deposit paid)
    let bk5_in = today.plus(6.days());
    let bk5 = Booking::update_or_create(
        Booking::booking_reference.eq("BK-2026-1005"),
        create!(Booking {
            resort: &ammariya,
            customer_name: "مشاري بن خالد الحربي",
            customer_phone: "0555556677",
            check_in_date: bk5_in,
            days_count: 1_i32,
            check_out_date: bk5_in.plus(1.day()),
            total_rent_amount: Decimal::from(1450),
            status: BookingStatus::Confirmed,
            notes: Some("حجز مؤكد بدفع 50% عربون".to_owned()),
            ..
        }),
    )
    .await?;

    BookingPayment::update_or_create(
        BookingPayment::receipt_number.eq("RCP-2026-1005-01"),
        create!(BookingPayment {
            booking: &bk5,
            payment_stage: PaymentStage::BookingDeposit,
            amount: Decimal::from(725),
            payment_method: PaymentMethod::PaymentLink,
            paid_at: now.minus(1.hour()),
            notes: Some("عربون تأكيد الحجز (50%)".to_owned()),
            ..
        }),
    )
    .await?;

    Ok(())
}
