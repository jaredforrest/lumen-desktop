use super::*;

fn provider() -> Result<()> {
    let root = PathBuf::from(env::var("LUMEN_CALENDAR_FIXTURE")?);
    let real = PathBuf::from(env::var("LUMEN_CALENDAR_REAL")?);
    let mut line = String::new();
    BufReader::new(std::io::stdin()).read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line)?;
    require(
        request["action"] == "list" || request["action"] == "load",
        "Read-only widget must not mutate or sync",
    )?;
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("requests.jsonl"))?;
    writeln!(log, "{}", serde_json::to_string(&request)?)?;
    if root.join("delay").exists() {
        pause(1500);
    }
    if root.join("unavailable").exists() {
        println!(
            "{}",
            json!({"error":"Synthetic calendar provider unavailable"})
        );
        return Ok(());
    }
    forward(&root, &real, request)
}
pub(super) fn run() -> Result<()> {
    if env::args_os()
        .next()
        .and_then(|path| PathBuf::from(path).file_name().map(|v| v.to_os_string()))
        .as_deref()
        == Some(std::ffi::OsStr::new("lumen-calendar"))
    {
        return provider();
    }
    let opt = options()?;
    if !opt.inside {
        return private_session();
    }
    setup(opt)?.check()
}
fn forward(root: &std::path::Path, real: &std::path::Path, request: Value) -> Result<()> {
    let mut forwarded = request;
    forwarded["action"] = json!("list");
    let mut child = Command::new(real)
        .env("XDG_DATA_HOME", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    {
        let input = child.stdin.as_mut().ok_or("Calendar stdin missing")?;
        writeln!(input, "{}", serde_json::to_string(&forwarded)?)?;
    }
    let output = child.wait_with_output()?;
    require(
        output.status.success(),
        format!(
            "Rust calendar failed: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    std::io::stdout().write_all(&output.stdout)?;
    Ok(())
}
