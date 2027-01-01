//! Isolated installed office round trips; capability reports are not a parity verdict.
use lumen_office_workflows::{Result, corpus, ensure, error, formats, rasters};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use wait_timeout::ChildExt;

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn text<'a>(value: &'a Value) -> Result<&'a str> {
    value
        .as_str()
        .ok_or_else(|| error(format!("Expected string: {value}")))
}
fn nonempty(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Array(v) => !v.is_empty(),
        Value::Object(v) => !v.is_empty(),
        Value::String(v) => !v.is_empty(),
        _ => true,
    }
}
fn command_str(program: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new(program).args(args).output()?;
    ensure(
        output.status.success(),
        format!(
            "{} {:?}: {}",
            program.display(),
            args,
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

#[derive(Clone)]
struct Options {
    writer: PathBuf,
    sheet: PathBuf,
    slides: PathBuf,
    pdf_tools: PathBuf,
    output: PathBuf,
    source: PathBuf,
    inside: bool,
    source_sha: String,
}

type Paths = BTreeMap<String, PathBuf>;
type Facts = BTreeMap<String, Value>;
#[path = "roundtrip/conversions.rs"]
mod conversions;
#[path = "roundtrip/copies.rs"]
mod copies;
#[path = "roundtrip/execution.rs"]
mod execution;
#[path = "roundtrip/isolation.rs"]
mod isolation;
#[path = "roundtrip/options.rs"]
mod options;
#[path = "roundtrip/pdf.rs"]
mod pdf;
#[path = "roundtrip/samples.rs"]
mod samples;
use isolation::outer;
fn isolated() -> Result<Value> {
    let uid = lumen_office_workflows::real_uid();
    let gid = lumen_office_workflows::real_gid();
    let pid = std::process::id();
    let hostname = fs::read_to_string("/proc/sys/kernel/hostname")?
        .trim()
        .to_owned();
    let home = env::var("HOME")?;
    ensure(
        uid != 0 && pid == 1 && hostname == "fixture" && home == "/home/fixture",
        "Private application boundary required",
    )?;
    let capabilities = fs::read_to_string("/proc/self/status")?
        .lines()
        .filter(|line| {
            ["CapEff:", "CapBnd:", "NoNewPrivs:"]
                .iter()
                .any(|prefix| line.starts_with(prefix))
        })
        .map(str::trim)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    Ok(json!({"uid":uid,"gid":gid,"hostname":hostname,"home":home,"capabilities":capabilities}))
}
struct CallResult {
    stdout: String,
    stderr: String,
    returncode: i32,
}
struct Workflow {
    options: Options,
    commands: Vec<Value>,
    capabilities: Vec<Value>,
}
#[path = "roundtrip/commands.rs"]
mod commands;
fn inside(options: Options) -> Result<()> {
    let isolation = isolated()?;
    let mut tools = BTreeMap::new();
    for path in [
        &options.writer,
        &options.sheet,
        &options.slides,
        &options.pdf_tool("pdfinfo"),
        &options.pdf_tool("pdftotext"),
        &options.pdf_tool("pdftoppm"),
    ] {
        tools.insert(path.display().to_string(), formats::digest(path)?);
    }
    let mut workflow = Workflow::new(options.clone());
    let mut report = json!({"isolation":isolation,"installedTools":tools,"source":options.source_sha,"commands":[],
            "capabilities":[],"workflowComplete":false,"harnessPassed":false});
    let outcome = workflow.execute(&mut report);
    report["commands"] = json!(workflow.commands);
    report["capabilities"] = json!(workflow.capabilities);
    if let Err(error) = &outcome {
        report["failure"] = json!(error.to_string());
    }
    save(&workflow.out("result.json"), &report)?;
    println!(
        "{}",
        serde_json::to_string(
            &json!({"harnessPassed":report["harnessPassed"],"workflowComplete":false,
                    "capabilityRecords":workflow.capabilities.len(),"result":"/artifacts/result.json"})
        )?
    );
    outcome
}
fn main() -> Result<()> {
    let options = Options::parse()?;
    if options.inside {
        inside(options)
    } else {
        outer(options)
    }
}
