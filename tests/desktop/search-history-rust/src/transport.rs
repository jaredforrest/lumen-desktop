use super::*;
fn helper_output() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var("LUMEN_HISTORY_FIXTURE_OUTPUT")?))
}
pub(super) fn locator() -> Result<()> {
    let out = helper_output()?;
    let args: Vec<String> = env::args().skip(1).collect();
    File::options()
        .append(true)
        .create(true)
        .open(out.join("locator.log"))?
        .write_all(format!("{}\n", args.join(" ")).as_bytes())?;
    print!("{}", fs::read_to_string(out.join("service.pid"))?);
    Ok(())
}
pub(super) fn fallback() -> Result<()> {
    let out = helper_output()?;
    let args: Vec<String> = env::args().skip(1).collect();
    File::options()
        .append(true)
        .create(true)
        .open(out.join("fallback.jsonl"))?
        .write_all(format!("{}\n", serde_json::to_string(&args)?).as_bytes())?;
    Ok(())
}
pub(super) fn transport() -> Result<()> {
    let out = helper_output()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line)?;
    if request["action"] == "record" && out.join("hold-record").exists() {
        fs::write(out.join("held-record"), &line)?;
        let until = Instant::now() + Duration::from_secs(10);
        while !out.join("release-record").exists() {
            require(Instant::now() < until, "Private held request expired")?;
            pause(20);
        }
    }
    let backend = PathBuf::from(env::var("LUMEN_SEARCH_HISTORY_BACKEND")?);
    let mut child = Command::new(backend)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("History child stdin missing")?
        .write_all(line.as_bytes())?;
    let result = child.wait_with_output()?;
    std::io::stdout().write_all(&result.stdout)?;
    require(
        result.status.success(),
        format!("History backend exited {}", result.status),
    )
}
