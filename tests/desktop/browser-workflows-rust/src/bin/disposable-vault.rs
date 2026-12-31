//! Disposable Vaultwarden web registration and Bitwarden CLI compatibility.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use lumen_browser_workflows_fixture::boundary::validate_inside;
use lumen_browser_workflows_fixture::protocol::PipeTransport;
use lumen_browser_workflows_fixture::vault_artifacts::{ArtifactSecrets, run_cli};
use lumen_browser_workflows_fixture::vault_https::{PrivateHttps, client_config, connect};
use lumen_browser_workflows_fixture::{Result, fail};
use rustls::ClientConfig;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const ORIGIN: &str = "https://127.0.0.1:8237";
#[path = "vault/options.rs"]
mod options;
use options::outer;
#[path = "vault/certificate.rs"]
mod certificate;
use certificate::generate_certificate;
#[path = "vault/services.rs"]
mod services;
use services::cleanup;
#[path = "vault/http.rs"]
mod http;
use http::http;
#[path = "vault/compatibility.rs"]
mod compatibility;
#[path = "vault/registration.rs"]
mod registration;
#[derive(Clone)]
struct Options {
    server: PathBuf,
    web: PathBuf,
    cli: PathBuf,
    browser: PathBuf,
    bus: PathBuf,
    tls_tool: PathBuf,
    trust_tool: PathBuf,
    font_config: PathBuf,
    output: PathBuf,
    inside: bool,
}
fn random() -> Result<String> {
    let mut bytes = [0; 24];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}
fn wait<T>(label: &str, seconds: u64, mut attempt: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        if let Some(value) = attempt()? {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("{label} timed out")));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
fn workflow(
    o: &Options,
    guard: &mut ArtifactSecrets,
    processes: &mut Vec<Child>,
    browser_slot: &mut Option<PipeTransport>,
    https_slot: &mut Option<PrivateHttps>,
) -> Result<Value> {
    validate_inside(&o.output)?;
    let (cert, key, ca) = generate_certificate(o)?;
    let tls = client_config(&ca)?;
    let mut environment = services::start(o, &ca, processes)?;
    *https_slot = Some(PrivateHttps::start(&cert, &key)?);
    wait("Private vault readiness", 15, || {
        Ok(http(Arc::clone(&tls), "GET", "/alive", None)
            .ok()
            .filter(|(status, _)| *status == 200))
    })?;
    let session = registration::open(o, &environment, browser_slot)?;
    let browser = browser_slot.as_mut().ok_or("Browser process missing")?;
    let email = guard.add(format!("fixture-{}@example.invalid", &random()?[..12]))?;
    let password = guard.add(random()?)?;
    environment.insert("LUMEN_FIXTURE_PASSWORD".into(), password.clone());
    let token = http::provision(tls, &email, guard)?;
    registration::register(browser, &session, &email, &token, &password)?;
    compatibility::check(o, &environment, guard, &email)?;
    Ok(
        json!({"passed":true,"checks":["private server signup-token provisioning","real web password \
            registration","CLI password login","create and decrypt synthetic login item","edit synthetic \
            login item","private server sync","lock refuses item access","password unlock retains \
            edited item","trash item and sync","logout"],"scope":"Disposable loopback Vaultwarden and actual CLI with \
            real web signup; no live account or extension claims","credentialsRetained":false}),
    )
}
fn inside(o: Options) -> Result<()> {
    let mut guard = ArtifactSecrets::new();
    let mut processes = Vec::new();
    let mut browser = None;
    let mut https = None;
    let work = workflow(&o, &mut guard, &mut processes, &mut browser, &mut https);
    let audited = cleanup(&mut processes, &mut browser, &mut https, &guard, &o.output);
    let mut result = work?;
    result["retainedFilesAudited"] = json!(audited?);
    result["serverWarnings"] = json!(
        fs::read_to_string(o.output.join("server.log"))?
            .lines()
            .filter(|line| line.contains("[WARN]"))
            .collect::<Vec<_>>()
    );
    fs::write(
        o.output.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&result)?),
    )?;
    Ok(())
}
fn main() {
    let result = Options::parse().and_then(|o| if o.inside { inside(o) } else { outer(o) });
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
