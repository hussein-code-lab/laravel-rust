use app::models::{Resort, User};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn resort_image_endpoints_enforce_admin_authentication(app: Application) -> laravel::Result<()> {
    let resort = Resort::factory().create().await?;
    let regular_user = User::factory().create().await?;

    app.post(format!("/api/admin/resorts/{}/images", resort.id))
        .attach("images[]", Attachment::fake_image("pool.png", 32, 32))
        .await
        .assert_unauthorized();

    app.delete(format!("/api/admin/resorts/{}/images", resort.id))
        .json(json!({ "image_url": format!("/uploads/resorts/{}/x.png", resort.id) }))
        .await
        .assert_unauthorized();

    app.post(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&regular_user)
        .attach("images[]", Attachment::fake_image("pool.png", 32, 32))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admin_can_upload_serve_and_safely_delete_resort_images(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let resort = create!(Resort::factory() {
        images: db::Json(Vec::<String>::new()),
    })
    .await?;

    // Minimal valid JPEG magic bytes + EOI marker
    let minimal_jpeg = vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01,
        0x00, 0x00, 0xFF, 0xD9,
    ];

    let body = app
        .post(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .attach("images[]", Attachment::fake_image("pool.png", 64, 64))
        .attach("images[]", Attachment::from_data(minimal_jpeg, "lounge.jpg"))
        .await
        .assert_created()
        .json();

    let images = body["images"].as_array().expect("images array");
    assert_eq!(images.len(), 2);

    let png_url = images[0].as_str().expect("png url").to_owned();
    let jpg_url = images[1].as_str().expect("jpg url").to_owned();

    assert!(png_url.starts_with(&format!("/uploads/resorts/{}/", resort.id)));
    assert!(png_url.ends_with(".png"));
    assert!(jpg_url.starts_with(&format!("/uploads/resorts/{}/", resort.id)));
    assert!(jpg_url.ends_with(".jpg"));

    // Uploaded image is served publicly as a static asset
    app.get(&png_url).await.assert_ok();

    // Path traversal attempt is rejected
    app.delete(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .json(json!({ "image_url": format!("/uploads/resorts/{}/../../../.env", resort.id) }))
        .await
        .assert_not_found();

    // Deleting a valid uploaded image removes it from DB and disk
    let after_delete = app
        .delete(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .json(json!({ "image_url": &png_url }))
        .await
        .assert_ok()
        .json();

    assert_eq!(after_delete["images"].as_array().unwrap().len(), 1);
    app.get(&png_url).await.assert_not_found();

    // Clean up second uploaded image and temporary test folder
    app.delete(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .json(json!({ "image_url": &jpg_url }))
        .await
        .assert_ok();

    let upload_dir = laravel::config()
        .app
        .public_path(format!("uploads/resorts/{}", resort.id));
    let _ = tokio::fs::remove_dir_all(upload_dir).await;

    Ok(())
}

#[laravel::test]
async fn admin_can_unlink_seed_image_without_deleting_shared_seed_file(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::resorts).await;
    let admin = User::factory().admin().create().await?;
    let resort = Resort::first_where(Resort::slug.eq("al-diriyah-royal-resort"))
        .await?
        .expect("seeded diriyah resort");

    let seed_url = "/uploads/resorts/seed/diriyah-pool.png";
    let updated = app
        .delete(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .json(json!({ "image_url": seed_url }))
        .await
        .assert_ok()
        .json();

    let remaining = updated["images"].as_array().unwrap();
    assert_eq!(remaining.len(), 2);
    assert!(!remaining.iter().any(|v| v == seed_url));

    // Shared seed asset remains available on disk and over HTTP
    app.get(seed_url).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn resort_image_upload_rejects_spoofed_mime_oversized_and_over_limit(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let resort = create!(Resort::factory() {
        images: db::Json((0..12).map(|i| format!("https://cdn.example.sa/{i}.jpg")).collect()),
    })
    .await?;

    // Spoofed HTML payload renamed to .jpg must be rejected by magic-byte inspection
    app.post(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .attach(
            "images[]",
            Attachment::from_data(b"<html><script>alert(1)</script></html>".to_vec(), "evil.jpg"),
        )
        .await
        .assert_unprocessable();

    // Oversized file (> 5 MB) must be rejected
    app.post(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .attach("images[]", Attachment::fake("huge.png", 5_200))
        .await
        .assert_unprocessable();

    // Exceeding 12 total images per resort must be rejected
    app.post(format!("/api/admin/resorts/{}/images", resort.id))
        .acting_as(&admin)
        .attach("images[]", Attachment::fake_image("extra.png", 32, 32))
        .await
        .assert_unprocessable();

    Ok(())
}
