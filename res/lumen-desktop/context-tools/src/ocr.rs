use super::{
    Path, PathBuf, ToolResult, Value, absolute, command, fs, json, temporary,
};
pub(super) fn ocr(value: &str, page: i64, seconds: Option<f64>) -> ToolResult<Value> {
    let path = absolute(value)?;
    let metadata = fs::metadata(&path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > 64 * 1024 * 1024 {
        return Err("Choose a local image, PDF or video up to 64 MB".into());
    }
    let work = temporary("lumen-ocr")?;
    let result = (|| {
        let source = if let Some(position) = seconds {
            video_frame(&path, &work, position)?
        } else if path
            .extension()
            .is_some_and(|part| part.eq_ignore_ascii_case("pdf"))
        {
            pdf_page(&path, &work, page)?
        } else {
            path.clone()
        };
        let result = command(
            "prlimit",
            &[
                "--as=1073741824",
                "--cpu=20",
                "--",
                "tesseract",
                source.to_str().ok_or("Invalid path")?,
                "stdout",
                "-l",
                "eng",
            ],
            None,
            25,
        )?;
        let text: String = String::from_utf8_lossy(&result)
            .chars()
            .take(32768)
            .collect();
        let text = text.trim();
        Ok(
            json!({"text":text,"message":if text.is_empty() { "No text recognized" }
                    else { "Text recognized locally" }}),
        )
    })();
    let _ = fs::remove_dir_all(work);
    result
}

fn pdf_page(path: &Path, work: &Path, page: i64) -> ToolResult<PathBuf> {
    let frame = work.join("page.png");
    let details = command(
        "prlimit",
        &[
            "--as=805306368",
            "--cpu=6",
            "--fsize=16777216",
            "--",
            "pdfinfo",
            path.to_str().ok_or("Invalid path")?,
        ],
        None,
        8,
    )?;
    let count = String::from_utf8_lossy(&details)
        .lines()
        .find_map(|line| {
            line.trim_start()
                .strip_prefix("Pages:")?
                .trim()
                .parse::<i64>()
                .ok()
        })
        .unwrap_or(1);
    let page = page.clamp(1, 100000).min(count.max(1)).to_string();
    command(
        "prlimit",
        &[
            "--as=805306368",
            "--cpu=6",
            "--fsize=16777216",
            "--",
            "pdftoppm",
            "-f",
            &page,
            "-singlefile",
            "-scale-to",
            "2000",
            "-png",
            path.to_str().ok_or("Invalid path")?,
            work.join("page").to_str().ok_or("Invalid path")?,
        ],
        None,
        8,
    )?;
    Ok(frame)
}
fn video_frame(path: &Path, work: &Path, position: f64) -> ToolResult<PathBuf> {
    if !(0.0..=86400.0).contains(&position) {
        return Err("Invalid video position".into());
    }
    let frame = work.join("frame.png");
    command(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-ss",
            &position.to_string(),
            "-i",
            path.to_str().ok_or("Invalid path")?,
            "-frames:v",
            "1",
            "-vf",
            "scale=1600:1600:force_original_aspect_ratio=decrease",
            frame.to_str().ok_or("Invalid path")?,
        ],
        None,
        15,
    )?;
    Ok(frame)
}
