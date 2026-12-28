use super::*;

fn append(path: &Path, value: &Value) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(f, "{value}")?;
    Ok(())
}
pub(super) fn records(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(fs::read_to_string(path)?
        .lines()
        .map(serde_json::from_str)
        .collect::<std::result::Result<_, _>>()?)
}
pub(super) fn image(path: &Path, rgb: [u8; 3]) -> Result<()> {
    Raster {
        width: 32,
        height: 32,
        pixels: rgb.repeat(32 * 32),
    }
    .save(path)
}
pub(super) fn uri(path: &Path) -> String {
    format!("file://{}", s(path).replace('%', "%25").replace(' ', "%20"))
}
pub(super) fn observer() -> Result<()> {
    let out = PathBuf::from(env::var("PREVIEW_ACTION_AUDIT")?);
    let name = env::args_os()
        .next()
        .and_then(|v| PathBuf::from(v).file_name().map(|n| n.to_owned()));
    if name.as_ref().is_some_and(|v| v == "xdg-open") {
        append(
            &out.join("opened.jsonl"),
            &json!(env::args().skip(1).collect::<Vec<_>>()),
        )?;
        return Ok(());
    }
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let data: Value = serde_json::from_str(&line)?;
    let source = PathBuf::from(data["path"].as_str().ok_or("context source")?);
    let bytes = fs::read(&source)?;
    let action = data["action"].as_str().ok_or("context action")?;
    append(
        &out.join("content.jsonl"),
        &json!({"action":action,"path":s(&source),"sha256":sha_file(&source)?,"pid":std::process::id()}),
    )?;
    while out.join("hold-content").exists() {
        pause(1000)
    }
    if action == "ocr" {
        println!(
            "{}",
            json!({"text":"Private recognized text","message":"Private observer"})
        )
    } else {
        let target = out.join(format!("subject-{}.png", std::process::id()));
        fs::write(&target, bytes)?;
        println!(
            "{}",
            json!({"subject":s(&target),"message":"Private extraction observer"})
        )
    }
    Ok(())
}

pub(super) fn node(tree: &Value, pid: u32, title: &str) -> Option<Value> {
    if tree["pid"].as_u64() == Some(pid as u64)
        && tree["name"] == title
        && tree["app_id"] == "org.quickshell"
    {
        return Some(tree.clone());
    }
    for key in ["nodes", "floating_nodes"] {
        for child in tree[key].as_array().into_iter().flatten() {
            if let Some(n) = node(child, pid, title) {
                return Some(n);
            }
        }
    }
    None
}
pub(super) fn descendants(pid: u32, out: &mut Vec<u32>) -> Result<()> {
    let p = format!("/proc/{pid}/task/{pid}/children");
    for part in fs::read_to_string(p)?.split_whitespace() {
        let child: u32 = part.parse()?;
        out.push(child);
        descendants(child, out).ok();
    }
    Ok(())
}
