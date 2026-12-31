//! Installed provider publication and format integrity in a disposable namespace.
use lumen_office_workflows::{Result, corpus, ensure, error, formats};
use serde_json::{Value, json};
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use wait_timeout::ChildExt;
use zip::ZipArchive;

struct Options {
    writer: PathBuf,
    grid: PathBuf,
    deck: PathBuf,
    output: PathBuf,
    inside: bool,
}
fn arguments() -> Result<Options> {
    let mut writer = None;
    let mut grid = None;
    let mut deck = None;
    let mut output = None;
    let mut inside = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--wordcraft") => {
                writer = Some(PathBuf::from(args.next().ok_or("Missing wordcraft")?))
            }
            Some("--gridcraft") => {
                grid = Some(PathBuf::from(args.next().ok_or("Missing gridcraft")?))
            }
            Some("--deckcraft") => {
                deck = Some(PathBuf::from(args.next().ok_or("Missing deckcraft")?))
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            Some("--inside") => inside = true,
            _ => return Err(error(format!("Unknown option: {}", arg.to_string_lossy()))),
        }
    }
    required(writer, grid, deck, output, inside)
}
fn required(
    writer: Option<PathBuf>,
    grid: Option<PathBuf>,
    deck: Option<PathBuf>,
    output: Option<PathBuf>,
    inside: bool,
) -> Result<Options> {
    let cwd = env::current_dir()?;
    let output = output.ok_or("Missing output")?;
    Ok(Options {
        writer: writer.ok_or("Missing wordcraft")?,
        grid: grid.ok_or("Missing gridcraft")?,
        deck: deck.ok_or("Missing deckcraft")?,
        output: if output.is_absolute() {
            output
        } else {
            cwd.join(output)
        },
        inside,
    })
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(value)?))?;
    Ok(())
}
fn check_tool(path: &Path) -> Result<PathBuf> {
    let canonical = path.canonicalize()?;
    ensure(
        canonical.starts_with("/nix/store") && canonical.is_file(),
        "Pinned installed provider required",
    )?;
    Ok(canonical)
}
fn outer(mut o: Options) -> Result<()> {
    o.writer = check_tool(&o.writer)?;
    o.grid = check_tool(&o.grid)?;
    o.deck = check_tool(&o.deck)?;
    fs::create_dir(&o.output)?;
    fs::set_permissions(&o.output, fs::Permissions::from_mode(0o700))?;
    let source = env::current_dir()?.canonicalize()?;
    let exe = env::current_exe()?;
    let exe_inside = if exe.starts_with(&source) {
        Path::new("/source").join(exe.strip_prefix(&source)?)
    } else {
        exe
    };
    let status = Command::new("lumen-application-isolation")
        .arg("run")
        .arg("--source")
        .arg(&source)
        .arg("--output")
        .arg(&o.output)
        .arg("--")
        .arg(exe_inside)
        .arg("--inside")
        .arg("--wordcraft")
        .arg(&o.writer)
        .arg("--gridcraft")
        .arg(&o.grid)
        .arg("--deckcraft")
        .arg(&o.deck)
        .arg("--output")
        .arg("/artifacts")
        .status()?;
    ensure(
        status.success(),
        format!("Provider fixture failed: {status}"),
    )
}

#[path = "save/commands.rs"]
mod commands;
#[path = "save/presentations.rs"]
mod presentations;
#[path = "save/publication.rs"]
mod publication;
use commands::{actions, invoke, package_contains, run_args};
use publication::provider;
fn inside(o: Options) -> Result<()> {
    ensure(
        unsafe { libc::getuid() } != 0
            && env::var("HOME")? == "/home/fixture"
            && !Path::new("/.old-root").exists(),
        "Disposable boundary missing",
    )?;
    let corpus = corpus::create()?;
    let mut records = Vec::new();
    provider(
        &o,
        "wordcraft",
        &o.writer,
        &corpus.writer,
        "docx",
        ".tmp",
        ("text.insert", json!({"text":"Edited copy marker"})),
        "word/document.xml",
        &mut records,
    )?;
    provider(
        &o,
        "gridcraft",
        &o.grid,
        &corpus.grid,
        "xlsx",
        ".sctmp",
        (
            "cell.set",
            json!({"cell":"A1","input":"Edited copy marker"}),
        ),
        "xl/workbook.xml",
        &mut records,
    )?;
    provider(
        &o,
        "deckcraft",
        &o.deck,
        &corpus.deck,
        "pptx",
        ".saving",
        ("slide.notes", json!({"text":"Edited copy marker"})),
        "ppt/presentation.xml",
        &mut records,
    )?;
    presentations::check(&o, &corpus, &mut records)?;
    save(
        &o.output.join("result.json"),
        &json!({"passed":true,"cases":records,
                "scope":
                    "Installed provider atomic publication and truthful format declarations in private namespaces"}),
    )
}
fn main() {
    let result = arguments().and_then(|o| if o.inside { inside(o) } else { outer(o) });
    if let Err(err) = result {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
