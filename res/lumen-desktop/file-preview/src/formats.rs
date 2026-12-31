use super::{Path, Result, Value, content, fs, json, pdf, uri};
use content::{document, media, text_preview};
use pdf::pdf;
pub(super) fn regular(
    path: &Path,
    metadata: &fs::Metadata,
    page: u32,
    resolution: u32,
    mut result: Value,
) -> Result<Value> {
    let mime = mime_guess::from_path(path).first_raw().unwrap_or("");
    result["mime"] = json!(mime);
    if mime.starts_with("image/") && metadata.len() > 32 * 1024 * 1024 {
        result["reason"] = json!("policy_limit");
        result["text"] = json!("Inline image previews support files up to 32 MiB");
        return Ok(result);
    }
    if [
        "image/png",
        "image/jpeg",
        "image/gif",
        "image/webp",
        "image/bmp",
    ]
    .contains(&mime)
        && metadata.len() <= 32 * 1024 * 1024
    {
        result["type"] = json!("image");
        result["reason"] = Value::Null;
        result["uri"] = json!(uri(path));
        result["text"] = json!("");
        return Ok(result);
    }
    if mime == "application/pdf" && metadata.len() <= 64 * 1024 * 1024 {
        return render_pdf(path, metadata, page, resolution, result);
    }
    if mime.starts_with("audio/") || mime.starts_with("video/") {
        return preview_media(path, result);
    }
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx") || ext.eq_ignore_ascii_case("odt"))
        && metadata.len() <= 64 * 1024 * 1024
    {
        if document(path, &mut result).is_err() {
            result["reason"] = json!("provider_failure");
            result["text"] = json!("Document preview unavailable");
        } else if result["type"] == "text" {
            result["reason"] = Value::Null;
        } else {
            result["reason"] = json!("policy_limit");
        }
        return Ok(result);
    }
    text_preview(path, &mut result)?;
    if result["type"] == "text" {
        result["reason"] = Value::Null;
    }
    Ok(result)
}
fn render_pdf(
    path: &Path,
    metadata: &fs::Metadata,
    page: u32,
    resolution: u32,
    mut result: Value,
) -> Result<Value> {
    if let Err(error) = pdf(path, metadata, page, resolution, &mut result) {
        result["reason"] = json!(if error == "Preview helper timed out" {
            "provider_timeout"
        } else {
            "provider_failure"
        });
        result["text"] = json!(if error == "Preview helper timed out" {
            "PDF preview timed out"
        } else {
            "PDF preview unavailable (encrypted, damaged, too complex, or renderer unavailable)"
        });
    } else {
        result["reason"] = Value::Null;
    }
    return Ok(result);
}
fn preview_media(path: &Path, mut result: Value) -> Result<Value> {
    if let Err(error) = media(path, &mut result) {
        result["reason"] = json!(if error == "Preview helper timed out" {
            "provider_timeout"
        } else {
            "provider_failure"
        });
        result["text"] = json!(if error == "Preview helper timed out" {
            "Media preview timed out"
        } else {
            "Media information unavailable"
        });
    } else {
        result["reason"] = Value::Null;
    }
    return Ok(result);
}
