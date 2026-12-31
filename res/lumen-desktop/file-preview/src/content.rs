use super::{
    File, OpenOptions, OpenOptionsExt, Path, Read, Result, Value, json,
    limited, uri,
};
pub(super) fn media(path: &Path, result: &mut Value) -> Result<()> {
    let bytes = limited(&[
        "ffprobe",
        "-v",
        "error",
        "-show_entries",
        "format=duration:stream=codec_type,codec_name,width,height,sample_rate,channels",
        "-of",
        "json",
        path.to_str().ok_or("Invalid path")?,
    ])?;
    let data: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let seconds = data["format"]["duration"]
        .as_str()
        .and_then(|value| value.parse::<f64>().ok())
        .or_else(|| data["format"]["duration"].as_f64())
        .unwrap_or(0.);
    if !seconds.is_finite() || seconds < 0. {
        return Err("Invalid media duration".into());
    }
    let whole = seconds as u64;
    let mut lines = vec![format!("Duration: {}:{:02}", whole / 60, whole % 60)];
    for stream in data["streams"].as_array().into_iter().flatten().take(8) {
        let kind = stream["codec_type"].as_str().unwrap_or("");
        let label = format!(
            "{}: {}",
            kind.chars().take(1).collect::<String>().to_uppercase()
                + &kind.chars().skip(1).collect::<String>(),
            stream["codec_name"].as_str().unwrap_or("")
        );
        let mut label = label;
        if let (Some(width), Some(height)) = (stream["width"].as_u64(), stream["height"].as_u64()) {
            label.push_str(&format!(" · {width} × {height}"));
        }
        if let Some(channels) = stream["channels"].as_u64() {
            label.push_str(&format!(" · {channels} channels"));
        }
        lines.push(label);
    }
    result["type"] = json!("media");
    result["uri"] = json!(uri(path));
    result["duration"] = json!(seconds);
    result["text"] = json!(lines.join("\n"));
    Ok(())
}
pub(super) fn document(path: &Path, result: &mut Value) -> Result<()> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let entry = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        "word/document.xml"
    } else {
        "content.xml"
    };
    let member = archive.by_name(entry).map_err(|e| e.to_string())?;
    if member.size() > 4 * 1024 * 1024 {
        result["text"] = json!("Document is too large for a quick preview");
        return Ok(());
    }
    let mut xml = String::new();
    member
        .take(4 * 1024 * 1024 + 1)
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;
    if xml.len() > 4 * 1024 * 1024 {
        return Err("Document too large".into());
    }
    let tree = roxmltree::Document::parse(&xml).map_err(|e| e.to_string())?;
    let paragraphs = tree
        .descendants()
        .filter(|node| node.is_element() && ["p", "h"].contains(&node.tag_name().name()))
        .map(|node| {
            node.descendants()
                .filter_map(|child| if child.is_text() { child.text() } else { None })
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    let text = paragraphs.join("\n");
    let truncated = text.chars().count() > 8192;
    result["type"] = json!("text");
    result["text"] = json!(if text.is_empty() {
        "No document text".into()
    } else {
        text.chars().take(8192).collect::<String>()
    });
    result["truncated"] = json!(truncated);
    Ok(())
}
pub(super) fn text_preview(path: &Path, result: &mut Value) -> Result<()> {
    let stream = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| e.to_string())?;
    if !stream.metadata().map_err(|e| e.to_string())?.is_file() {
        return Ok(());
    }
    let mut raw = Vec::new();
    stream
        .take(8193)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    if raw.contains(&0) {
        return Ok(());
    }
    let source = &raw[..raw.len().min(8192)];
    let text = match std::str::from_utf8(source) {
        Ok(text) => text,
        Err(error) if raw.len() > 8192 && error.error_len().is_none() => {
            std::str::from_utf8(&source[..error.valid_up_to()]).map_err(|e| e.to_string())?
        }
        Err(_) => return Ok(()),
    };
    if text
        .chars()
        .any(|character| character < ' ' && !"\n\r\t".contains(character))
    {
        return Ok(());
    }
    let lines = text.lines().collect::<Vec<_>>();
    result["type"] = json!("text");
    result["text"] = json!(
        lines
            .iter()
            .take(80)
            .copied()
            .collect::<Vec<_>>()
            .join("\n")
    );
    result["truncated"] = json!(raw.len() > 8192 || lines.len() > 80);
    Ok(())
}
