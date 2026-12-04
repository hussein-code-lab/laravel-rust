use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use laravel::db;
use laravel::http::{Created, UploadedFile};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::Resort;

const MAX_IMAGES_PER_RESORT: usize = 12;
const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreResortImages {
    #[validate(
        required,
        min_items(1),
        max_items(12),
        each(mimes("image/jpeg", "image/png", "image/webp"), max_kilobytes(5120))
    )]
    pub images: Vec<UploadedFile>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DestroyResortImage {
    #[validate(required, max_length(500))]
    pub image_url: String,
}

pub async fn store(mut resort: Resort, Valid(input): Valid<StoreResortImages>) -> laravel::Result<Created<Resort>> {
    let current_count = resort.images.0.len();
    let incoming_count = input.images.len();

    if current_count + incoming_count > MAX_IMAGES_PER_RESORT {
        invalid!(
            images => format!(
                "الحد الأقصى للصور هو {MAX_IMAGES_PER_RESORT} صورة لكل استراحة (الحالي: {current_count})."
            )
        );
    }

    let upload_dir = resort_upload_dir(resort.id);
    tokio::fs::create_dir_all(&upload_dir)
        .await
        .context("failed to create resort upload directory")?;

    let mut written_paths: Vec<PathBuf> = Vec::with_capacity(incoming_count);
    let mut new_urls: Vec<String> = Vec::with_capacity(incoming_count);

    for file in input.images {
        if file.size() > MAX_IMAGE_BYTES {
            cleanup_files(&written_paths).await;
            invalid!(images => "يجب ألا يتجاوز حجم كل صورة 5 ميجابايت.");
        }

        let Some(ext) = verified_image_extension(&file) else {
            cleanup_files(&written_paths).await;
            invalid!(images => "يُسمح فقط برفع صور بصيغة JPEG أو PNG أو WebP.");
        };

        let bytes = match file.bytes().await {
            Ok(bytes) => bytes,
            Err(error) => {
                cleanup_files(&written_paths).await;
                return Err(error.into());
            }
        };

        let filename = format!("{}.{ext}", laravel::str::uuid());
        let file_path = upload_dir.join(&filename);

        if let Err(error) = tokio::fs::write(&file_path, &bytes).await {
            cleanup_files(&written_paths).await;
            return Err(error.into());
        }

        written_paths.push(file_path);
        new_urls.push(format!("/uploads/resorts/{}/{filename}", resort.id));
    }

    let mut images = resort.images.0.clone();
    images.extend(new_urls);

    if let Err(error) = update!(resort {
        images: db::Json(images),
    })
    .await
    {
        cleanup_files(&written_paths).await;
        return Err(error);
    }

    Ok(Created(resort))
}

pub async fn destroy(mut resort: Resort, Valid(input): Valid<DestroyResortImage>) -> laravel::Result<Json<Resort>> {
    let image_url = input.image_url.trim();

    if !resort.images.0.iter().any(|url| url == image_url) {
        laravel::abort!(404, "الصورة المطلوبة غير موجودة في معرض هذه الاستراحة.");
    }

    let upload_prefix = format!("/uploads/resorts/{}/", resort.id);
    let seed_prefix = "/uploads/resorts/seed/";

    if let Some(filename) = image_url.strip_prefix(&upload_prefix) {
        if !is_safe_filename(filename) {
            invalid!(image_url => "مسار الصورة غير صالح.");
        }

        let upload_dir = resort_upload_dir(resort.id);
        let target_path = upload_dir.join(filename);

        if tokio::fs::try_exists(&target_path).await.unwrap_or(false) {
            let canonical_dir = tokio::fs::canonicalize(&upload_dir)
                .await
                .context("failed to resolve resort upload directory")?;
            let canonical_target = tokio::fs::canonicalize(&target_path)
                .await
                .context("failed to resolve target image path")?;

            if !canonical_target.starts_with(&canonical_dir) {
                invalid!(image_url => "مسار الصورة غير مسموح به.");
            }

            tokio::fs::remove_file(&canonical_target)
                .await
                .context("failed to delete resort image file")?;
        }
    } else if let Some(filename) = image_url.strip_prefix(seed_prefix) {
        if !is_safe_filename(filename) {
            invalid!(image_url => "مسار الصورة غير صالح.");
        }
        // Preserve shared seed assets on disk while unlinking the URL from this resort's gallery...
    } else {
        invalid!(image_url => "مسار الصورة غير صالح أو خارج مجلد الاستراحة.");
    }

    let mut images = resort.images.0.clone();
    images.retain(|url| url != image_url);

    update!(resort {
        images: db::Json(images),
    })
    .await?;

    Ok(Json(resort))
}

fn resort_upload_dir(resort_id: u64) -> PathBuf {
    laravel::config()
        .app
        .public_path(format!("uploads/resorts/{resort_id}"))
}

fn verified_image_extension(file: &UploadedFile) -> Option<&'static str> {
    // `UploadedFile::content_type()` inspects file magic bytes rather than trusting the client extension...
    match file.content_type() {
        Some("image/jpeg") => Some("jpg"),
        Some("image/png") => Some("png"),
        Some("image/webp") => Some("webp"),
        _ => None,
    }
}

fn is_safe_filename(filename: &str) -> bool {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
        || filename.contains('\0')
    {
        return false;
    }

    Path::new(filename).file_name() == Some(OsStr::new(filename))
}

async fn cleanup_files(paths: &[PathBuf]) {
    for path in paths {
        let _ = tokio::fs::remove_file(path).await;
    }
}
