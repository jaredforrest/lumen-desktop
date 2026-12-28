//! Provider-scoped office records from immutable, partial fixture evidence.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
type Result<T> = std::result::Result<T, String>;
const PROVIDERS: [(&str, &str, &str, &str); 3] = [
    ("writer", "ai.storyteller.wordcraft", "wordcraft", "docx"),
    ("sheet", "ai.storyteller.gridcraft", "gridcraft", "xlsx"),
    ("slides", "ai.storyteller.deckcraft", "deckcraft", "pptx"),
];
fn scope(capability: &str) -> &'static str {
    match capability {
        "APP-OFFICE-01" => {
            "interactive styling, paragraphs, sections, tables, images, links, stories and review operations"
        }
        "APP-OFFICE-02" => {
            "interactive calculation, formatting, sorting, filtering, charts, sheets and print ranges"
        }
        "APP-OFFICE-03" => "interactive layouts, notes, transitions and presenter view",
        "APP-OFFICE-04" => {
            "template creation, recent-entry removal, killed-process recovery and newer-source protection"
        }
        "APP-OFFICE-05" => {
            "conversion-loss warning cancellation, save failure and print-dialog acceptance"
        }
        "APP-OFFICE-06" => "collaboration, change review and version history assessed separately",
        "APP-OFFICE-07" => {
            "interactive PDF navigation, search, selection, zoom, rotation, annotations, forms and signatures"
        }
        "WF-OFFICE-01" => {
            "complete native reopen, reversible edit, dirty-close Save/Discard/error and killed-process recovery"
        }
        _ => unreachable!("known office capability"),
    }
}
fn load(path: &Path) -> Result<(Value, Value)> {
    let raw = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let value =
        serde_json::from_slice(&raw).map_err(|error| format!("{}: {error}", path.display()))?;
    let reference = json!({
        "path": path.to_string_lossy(),
        "sha256": format!("{:x}", Sha256::digest(&raw)),
    });
    Ok((value, reference))
}
fn provider_version<'a>(path: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!("-{name}-");
    path.match_indices(&marker).find_map(|(offset, _)| {
        let remainder = &path[offset + marker.len()..];
        let (version, _) = remainder.split_once("/bin/")?;
        (!version.is_empty() && !version.contains('/')).then_some(version)
    })
}
fn generate(cli_path: &Path, gui_paths: &[PathBuf]) -> Result<Value> {
    let (cli, cli_reference) = load(cli_path)?;
    if cli.get("harnessPassed") != Some(&Value::Bool(true)) {
        return Err("A successful scoped CLI report is required".into());
    }
    let gui = evidence::gui_reports(gui_paths)?;
    let mut records = Vec::new();
    let installed = cli.get("installedTools").and_then(Value::as_object);
    for (app, provider, name, extension) in PROVIDERS {
        let suffix = format!("/{name}-cli");
        let tools = installed
            .into_iter()
            .flat_map(|tools| tools.iter())
            .filter(|(path, _)| path.ends_with(&suffix))
            .collect::<Vec<_>>();
        if tools.len() != 1 {
            return Err("Expected one exact provider tool".into());
        }
        let (tool, digest) = tools[0];
        let version = provider_version(tool, name).ok_or("Provider version was not captured")?;
        let own = match app {
            "writer" => "APP-OFFICE-01",
            "sheet" => "APP-OFFICE-02",
            _ => "APP-OFFICE-03",
        };
        for capability in [
            own,
            "APP-OFFICE-04",
            "APP-OFFICE-05",
            "APP-OFFICE-06",
            "WF-OFFICE-01",
        ] {
            let observations =
                evidence::observations(&cli, &cli_reference, &gui, capability, app, extension);
            records.push(records::capability_record(
                observations,
                capability,
                provider,
                version,
                tool,
                digest,
            ));
        }
    }
    records.push(records::pdf_record());
    Ok(json!({
        "schema": 1,
        "records": records,
        "complete": false,
        "notes": [
            "Historical CLI capability entries are scoped action observations, not full capability records.",
            "No interactive reference platform measurements are available.",
            "An untested action is not an unsupported or externally blocked action.",
        ],
    }))
}
fn parse_args() -> Result<(PathBuf, Vec<PathBuf>, PathBuf)> {
    let mut cli = None;
    let mut gui = Vec::new();
    let mut output = None;
    let mut args = env::args_os().skip(1);
    while let Some(argument) = args.next() {
        let value = args
            .next()
            .ok_or_else(|| format!("Missing value after {}", argument.to_string_lossy()))?;
        match argument.to_str() {
            Some("--cli") if cli.is_none() => cli = Some(PathBuf::from(value)),
            Some("--gui") => gui.push(PathBuf::from(value)),
            Some("--output") if output.is_none() => output = Some(PathBuf::from(value)),
            _ => {
                return Err(format!(
                    "Unexpected argument {}",
                    argument.to_string_lossy()
                ));
            }
        }
    }
    Ok((
        cli.ok_or("--cli is required")?,
        gui,
        output.ok_or("--output is required")?,
    ))
}
fn run() -> Result<()> {
    let (cli, gui, output) = parse_args()?;
    let record = generate(&cli, &gui)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)
        .map_err(|error| format!("{}: {error}", output.display()))?;
    serde_json::to_writer_pretty(&mut file, &record).map_err(|error| error.to_string())?;
    file.write_all(b"\n").map_err(|error| error.to_string())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
mod evidence;
mod records;
#[cfg(test)]
mod tests;
