//! Bounded annotations exported as a new PNG through an exclusive directory entry.
use crate::captured::Unavailable;
use crate::preview::local_uri;
use image::{ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Rgba, RgbaImage};
use serde_json::{Value, json};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Seek, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

mod publication;
mod recipe;
mod render;
use publication::{destination, publish};
use recipe::{Stroke, Tool, recipe};
use render::{draw, plan};
const MAX_PIXELS: u64 = 32_000_000;
fn unavailable(reason: &'static str, message: &'static str) -> Unavailable {
    Unavailable { reason, message }
}
fn canceled(cancel: &AtomicBool) -> Result<(), Unavailable> {
    if cancel.load(Ordering::SeqCst) {
        Err(unavailable("canceled", "Image export canceled"))
    } else {
        Ok(())
    }
}
fn open_resource(resource: &Path) -> Result<File, Unavailable> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(resource)
        .map_err(|_| unavailable("source_changed", "The retained image is unavailable"))?;
    if !file.metadata().is_ok_and(|info| info.is_file()) {
        return Err(unavailable(
            "source_changed",
            "The retained image is unavailable",
        ));
    }
    Ok(file)
}
fn inspect(resource: &Path) -> Result<(File, ImageFormat, u32, u32, u8), Unavailable> {
    let file = open_resource(resource)?;
    let reader =
        ImageReader::new(BufReader::new(file.try_clone().map_err(|_| {
            unavailable("source_changed", "The retained image is unavailable")
        })?))
        .with_guessed_format()
        .map_err(|_| unavailable("unsupported", "This image cannot be decoded for markup"))?;
    let format = reader
        .format()
        .filter(|format| {
            matches!(
                format,
                ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
            )
        })
        .ok_or_else(|| {
            unavailable(
                "unsupported",
                "Markup supports still PNG, JPEG and WebP images",
            )
        })?;
    if format == ImageFormat::WebP {
        let decoder =
            image::codecs::webp::WebPDecoder::new(BufReader::new(open_resource(resource)?))
                .map_err(|_| {
                    unavailable("unsupported", "This image cannot be decoded for markup")
                })?;
        if decoder.has_animation() {
            return Err(unavailable(
                "unsupported",
                "Markup supports still PNG, JPEG and WebP images",
            ));
        }
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| unavailable("unsupported", "This image cannot be decoded for markup"))?;
    let (width, height) = decoder.dimensions();
    if width as u64 * height as u64 > MAX_PIXELS {
        return Err(unavailable(
            "policy_limit",
            "Markup supports images up to 32 million pixels",
        ));
    }
    let orientation = decoder
        .orientation()
        .map_err(|_| unavailable("unsupported", "This image cannot be decoded for markup"))?
        .to_exif();
    Ok((file, format, width, height, orientation))
}
pub fn describe(resource: &Path) -> Result<Value, Unavailable> {
    let (_, format, width, height, orientation) = inspect(resource)?;
    let format = match format {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::WebP => "WEBP",
        _ => unreachable!(),
    };
    Ok(
        json!({"supported":true,"width":width,"height":height,"format":format,"orientation":orientation}),
    )
}
fn decode(resource: &Path) -> Result<image::DynamicImage, Unavailable> {
    let (mut source, _, width, height, _) = inspect(resource)?;
    source
        .rewind()
        .map_err(|_| unavailable("source_changed", "The retained image is unavailable"))?;
    let image = ImageReader::new(BufReader::new(source))
        .with_guessed_format()
        .map_err(|_| unavailable("unsupported", "This image cannot be decoded for markup"))?
        .decode()
        .map_err(|_| unavailable("unsupported", "This image cannot be decoded for markup"))?;
    if image.width() != width || image.height() != height {
        return Err(unavailable("source_changed", "The retained image changed"));
    }
    Ok(image)
}
pub fn save(
    resource: &Path,
    original: &Path,
    parameters: &Value,
    cancel: &AtomicBool,
    validate: &impl Fn() -> Result<(), Unavailable>,
) -> Result<Value, Unavailable> {
    let fields = parameters
        .as_object()
        .ok_or_else(|| unavailable("invalid_request", "Invalid markup export request"))?;
    if fields.len() != 2 || !fields.contains_key("strokes") || !fields.contains_key("destination") {
        return Err(unavailable(
            "invalid_request",
            "Invalid markup export request",
        ));
    }
    let strokes = recipe(&parameters["strokes"])?;
    let target = destination(&parameters["destination"])?;
    canceled(cancel)?;
    validate()?;
    let image = decode(resource)?;
    let planned = plan(&strokes, (image.width(), image.height()))?;
    let mut image = image.to_rgba8();
    draw(&mut image, &planned, cancel)?;
    publish(&image, &target, original, cancel, validate)
}

#[cfg(test)]
mod tests;
