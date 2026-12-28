use super::*;
fn append_json(path: &Path, value: &Value) -> Result<()> {
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{}", serde_json::to_string(value)?)?;
    Ok(())
}
pub(super) fn json_lines(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    fs::read_to_string(path)?
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}
pub(super) fn gate() -> Result<i32> {
    let root = PathBuf::from(env::var("LUMEN_OVERVIEW_GATE_ROOT")?);
    let real = immutable(Path::new(&env::var("LUMEN_REAL_OVERVIEW")?))?;
    let (input, request) = read_request(&root)?;
    let reply = backend(real, &input)?;
    record(&root, &reply, &request)?;
    if root.join("hold").exists() && request["action"] == "status" {
        fs::write(root.join("held"), "snapshot-ready")?;
        let until = Instant::now() + Duration::from_secs(10);
        while !root.join("release").exists() && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        if !root.join("release").exists() {
            return Ok(8);
        }
    }
    std::io::stdout().write_all(&reply.stdout)?;
    std::io::stderr().write_all(&reply.stderr)?;
    Ok(reply.status.code().unwrap_or(1))
}

fn backend(real: PathBuf, input: &str) -> Result<std::process::Output> {
    let mut process = Command::new("timeout")
        .arg("8s")
        .arg(real)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    process
        .stdin
        .take()
        .ok_or("Backend stdin missing")?
        .write_all(input.as_bytes())?;
    let reply = process.wait_with_output()?;
    Ok(reply)
}
fn record(root: &Path, reply: &std::process::Output, request: &Value) -> Result<()> {
    let response: Value = serde_json::from_slice(&reply.stdout)?;
    append_json(
        &root.join("responses.jsonl"),
        &json!({"request":request,"reply":response}),
    )?;
    Ok(())
}
fn read_request(root: &Path) -> Result<(String, Value)> {
    let mut input = String::new();
    std::io::stdin().read_line(&mut input)?;
    let request: Value = serde_json::from_str(&input)?;
    append_json(&root.join("requests.jsonl"), &request)?;
    Ok((input, request))
}
