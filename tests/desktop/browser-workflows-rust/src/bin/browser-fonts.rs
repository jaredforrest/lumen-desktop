//! Explicit, disposable browser font selection and paint audit.
use base64::Engine;
use lumen_browser_workflows_fixture::{Result, fail, protocol::PipeTransport};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[path = "fonts/cases.rs"]
mod cases;
#[path = "fonts/observation.rs"]
mod observation;
use cases::{page, validate};
fn args() -> Result<(PathBuf, PathBuf, PathBuf, PathBuf)> {
    let mut options = BTreeMap::new();
    let mut input = env::args_os().skip(1);
    while let Some(key) = input.next() {
        let value = input.next().ok_or_else(|| fail("Missing argument value"))?;
        let key = key.to_str().ok_or_else(|| fail("Non-UTF8 argument"))?;
        if !["--browser", "--profile", "--output", "--cases"].contains(&key)
            || options
                .insert(key.to_owned(), PathBuf::from(value))
                .is_some()
        {
            return Err(fail("Unexpected or repeated argument"));
        }
    }
    let get = |key: &str| {
        options
            .get(key)
            .cloned()
            .ok_or_else(|| fail(format!("Missing {key}")))
    };
    Ok((
        get("--browser")?,
        get("--profile")?,
        get("--output")?,
        get("--cases")?,
    ))
}

fn request(
    transport: &mut PipeTransport,
    session: Option<&str>,
    method: &str,
    params: Value,
) -> Result<Value> {
    transport.request(method, params, session, Duration::from_secs(15))
}

fn run() -> Result<()> {
    let (browser, profile, output, case_file) = args()?;
    let browser = browser.canonicalize()?;
    if !browser.starts_with("/nix/store") || !browser.is_file() {
        return Err(fail("Immutable browser executable required"));
    }
    if !profile.starts_with("/home/fixture")
        || profile.components().any(|part| part.as_os_str() == "..")
    {
        return Err(fail("Explicit private browser profile required"));
    }
    if !output.starts_with("/artifacts")
        || !output.is_dir()
        || output.components().any(|part| part.as_os_str() == "..")
    {
        return Err(fail("Explicit artifact directory required"));
    }
    let data: Value = serde_json::from_slice(&fs::read(case_file)?)?;
    let rows = validate(&data)?;
    fs::create_dir(&profile)?;
    let html = page(rows);
    let command = vec![
        browser.display().to_string(),
        format!("--user-data-dir={}", profile.display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--headless".into(),
        "--disable-gpu".into(),
        "--remote-debugging-pipe".into(),
        "about:blank".into(),
    ];
    let environment: BTreeMap<String, String> = env::vars().collect();
    let mut transport = PipeTransport::start(&command, &environment, &output.join("browser.log"))?;
    let result = audit(&mut transport, rows, &html, (&browser, &output), &command);
    let cleanup = transport.close();
    result?;
    cleanup
}

fn audit(
    transport: &mut PipeTransport,
    rows: &[Value],
    html: &str,
    (browser, output): (&Path, &Path),
    command: &[String],
) -> Result<()> {
    let version = request(transport, None, "Browser.getVersion", json!({}))?;
    let session = observation::open_page(transport, html)?;
    let observations = observation::observe(transport, &session, rows, output)?;
    let screenshot = request(
        transport,
        Some(&session),
        "Page.captureScreenshot",
        json!({"format":"png"}),
    )?["data"]
        .as_str()
        .ok_or_else(|| fail("Screenshot data absent"))?
        .to_owned();
    let image = base64::engine::general_purpose::STANDARD.decode(screenshot)?;
    if !image.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(fail("Expected painted PNG"));
    }
    fs::write(output.join("browser-fonts.png"), image)?;
    let result = json!({
        "browser": browser,
        "launcherSha256": format!("{:x}",Sha256::digest(fs::read(browser)?)),
        "version": version,
        "command": command,
        "observations": observations,
        "passed": true,
        "scope": "Actual headless page font selection and screenshot; \
            native chrome and external pages are outside this fixture"
    });
    fs::write(
        output.join("browser-fonts-result.json"),
        format!("{}\n", serde_json::to_string_pretty(&result)?),
    )?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
