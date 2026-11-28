use crate::application::error::{AppError, InfraError};

/// Quality of the lossy WebP re-encoding of the JPEG images the callers download (0-100).
const WEBP_QUALITY: f32 = 90.0;

pub(super) fn jpeg_to_webp(jpeg: &[u8]) -> Result<Vec<u8>, AppError> {
    let rgb = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .map_err(|e| InfraError::CallError(format!("invalid JPEG image: {e}")))?
        .to_rgb8();
    let webp =
        webp::Encoder::from_rgb(rgb.as_raw(), rgb.width(), rgb.height()).encode(WEBP_QUALITY);
    Ok(webp.to_vec())
}
