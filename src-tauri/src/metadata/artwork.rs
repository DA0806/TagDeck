use base64::Engine;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use lofty::picture::{MimeType, Picture, PictureType};
use serde::{Deserialize, Serialize};
use std::io::Cursor;

use crate::errors::{AppResult, TagDeckError};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkTransformRequest {
    pub data_base64: String,
    pub crop_square: bool,
    pub target_size: Option<u32>,
    pub output_format: String,
    pub jpeg_quality: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkTransformResponse {
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub byte_size: usize,
    pub data_base64: String,
}

pub fn mime_to_str(mime: Option<&MimeType>) -> String {
    match mime {
        Some(MimeType::Jpeg) => "image/jpeg".to_string(),
        Some(MimeType::Png) => "image/png".to_string(),
        Some(MimeType::Gif) => "image/gif".to_string(),
        Some(MimeType::Bmp) => "image/bmp".to_string(),
        Some(MimeType::Tiff) => "image/tiff".to_string(),
        Some(MimeType::Unknown(s)) => s.clone(),
        _ => "image/jpeg".to_string(),
    }
}

pub fn str_to_mime(mime: &str) -> MimeType {
    match mime.trim().to_ascii_lowercase().as_str() {
        "image/jpeg" | "image/jpg" => MimeType::Jpeg,
        "image/png" => MimeType::Png,
        "image/gif" => MimeType::Gif,
        "image/bmp" => MimeType::Bmp,
        "image/tiff" => MimeType::Tiff,
        other => MimeType::Unknown(other.to_string()),
    }
}

pub fn image_dimensions(bytes: &[u8]) -> (Option<u32>, Option<u32>) {
    match image::load_from_memory(bytes) {
        Ok(img) => {
            let (w, h) = img.dimensions();
            (Some(w), Some(h))
        }
        Err(_) => (None, None),
    }
}

pub fn create_thumbnail_data_url(bytes: &[u8]) -> Option<String> {
    let img = image::load_from_memory(bytes).ok()?;
    let thumb = img.resize_to_fill(72, 72, FilterType::Triangle);
    let mut buf = Cursor::new(Vec::new());
    thumb
        .to_rgb8()
        .write_to(&mut buf, ImageFormat::Jpeg)
        .ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
    Some(format!("data:image/jpeg;base64,{}", b64))
}

pub fn inspect_image_bytes(data_base64: &str) -> AppResult<ArtworkTransformResponse> {
    let bytes = decode_base64_payload(data_base64)?;
    let format = image::guess_format(&bytes)
        .map_err(|e| TagDeckError::ImageError(format!("Unsupported or invalid image: {}", e)))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| TagDeckError::ImageError(format!("Failed to decode image: {}", e)))?;
    let (w, h) = img.dimensions();
    let mime = match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::WebP => "image/webp",
        ImageFormat::Gif => "image/gif",
        ImageFormat::Bmp => "image/bmp",
        _ => "application/octet-stream",
    };

    Ok(ArtworkTransformResponse {
        mime_type: mime.to_string(),
        width: w,
        height: h,
        byte_size: bytes.len(),
        data_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
    })
}

pub fn transform_artwork(req: &ArtworkTransformRequest) -> AppResult<ArtworkTransformResponse> {
    let raw_bytes = decode_base64_payload(&req.data_base64)?;
    let mut img: DynamicImage = image::load_from_memory(&raw_bytes)
        .map_err(|e| TagDeckError::ImageError(format!("Failed to decode image: {}", e)))?;

    if req.crop_square {
        let (w, h) = img.dimensions();
        let side = w.min(h);
        let x = (w - side) / 2;
        let y = (h - side) / 2;
        img = img.crop_imm(x, y, side, side);
    }

    if let Some(size) = req.target_size {
        let clamped = size.clamp(64, 4096);
        img = img.resize_exact(clamped, clamped, FilterType::Lanczos3);
    }

    let (w, h) = img.dimensions();
    let mut out = Cursor::new(Vec::new());

    let mime_type = if req.output_format.eq_ignore_ascii_case("png") {
        img.write_to(&mut out, ImageFormat::Png)
            .map_err(|e| TagDeckError::ImageError(e.to_string()))?;
        "image/png".to_string()
    } else {
        let quality = req.jpeg_quality.clamp(30, 100);
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
        let rgb = img.to_rgb8();
        encoder
            .encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
            .map_err(|e| TagDeckError::ImageError(e.to_string()))?;
        "image/jpeg".to_string()
    };

    let encoded = out.into_inner();
    let byte_size = encoded.len();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&encoded);

    Ok(ArtworkTransformResponse {
        mime_type,
        width: w,
        height: h,
        byte_size,
        data_base64: b64,
    })
}

pub fn decode_base64_payload(input: &str) -> AppResult<Vec<u8>> {
    let stripped = input
        .split_once("base64,")
        .map(|(_, rest)| rest)
        .unwrap_or(input);
    base64::engine::general_purpose::STANDARD
        .decode(stripped.trim())
        .map_err(|e| TagDeckError::ImageError(format!("Invalid base64 image payload: {}", e)))
}

pub fn build_lofty_picture(
    pic_type: PictureType,
    mime_type: &str,
    description: Option<String>,
    data_base64: &str,
) -> AppResult<Picture> {
    let bytes = decode_base64_payload(data_base64)?;
    // Verify the payload is a valid image before embedding
    let _ = image::guess_format(&bytes)
        .map_err(|e| TagDeckError::ImageError(format!("Invalid embedded artwork bytes: {}", e)))?;
    Ok(Picture::new_unchecked(
        pic_type,
        Some(str_to_mime(mime_type)),
        description.filter(|d| !d.is_empty()),
        bytes,
    ))
}
