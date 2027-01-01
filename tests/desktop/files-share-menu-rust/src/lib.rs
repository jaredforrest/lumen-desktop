//! Private offscreen acceptance for the production Files share menu.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
pub fn require(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
pub struct Options {
    pub launcher: PathBuf,
    pub fontconfig: PathBuf,
    pub output: PathBuf,
    pub window_source: Option<PathBuf>,
    pub inside: bool,
    pub run: bool,
}
pub fn options() -> Result<Options> {
    let mut launcher = None;
    let mut fontconfig = None;
    let mut output = None;
    let mut window_source = None;
    let mut inside = false;
    let mut run = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--fontconfig") => {
                fontconfig = Some(PathBuf::from(args.next().ok_or("Missing fontconfig")?))
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            Some("--window-source") => {
                window_source = Some(PathBuf::from(args.next().ok_or("Missing window source")?))
            }
            Some("--inside") => inside = true,
            Some("--run") => run = true,
            _ => return Err(fail("Unknown Files share menu option")),
        }
    }
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        fontconfig: fontconfig.ok_or("--fontconfig required")?,
        output: output.ok_or("--output required")?,
        window_source,
        inside,
        run,
    })
}
use runtime::{command_args, file_hash, find_program, tree_hash};
pub use runtime::{copy_tree, digest, immutable, launcher_environment, replace_once};
pub fn outer(options: &Options) -> Result<()> {
    let repo = fs::canonicalize(env::current_dir()?)?;
    let output = if options.output.is_absolute() {
        options.output.clone()
    } else {
        repo.join(&options.output)
    };
    require(!output.exists(), "Fresh artifact directory required")?;
    let launcher = immutable(&options.launcher)?;
    let fontconfig = immutable(&options.fontconfig)?;
    let window_source = options
        .window_source
        .as_ref()
        .map(|value| immutable(value))
        .transpose()?;
    let before = tree_hash(&repo.join("res/lumen-desktop"))?;
    fs::create_dir_all(&output)?;
    fs::set_permissions(&output, fs::Permissions::from_mode(0o700))?;
    let status = run_private(&repo, &output, &launcher, &fontconfig, window_source)?;
    record_outcome(&repo, &output, (&launcher, &fontconfig), &before, &status)
}
pub use boundary::{inner, inner_with_timeout, private_environment};

fn run_private(
    repo: &std::path::Path,
    output: &std::path::Path,
    launcher: &std::path::Path,
    fontconfig: &std::path::Path,
    window_source: Option<PathBuf>,
) -> Result<std::process::ExitStatus> {
    let private = Options {
        launcher: launcher.to_path_buf(),
        fontconfig: fontconfig.to_path_buf(),
        output: PathBuf::from("/artifacts"),
        window_source,
        inside: true,
        run: false,
    };
    let environment = launcher_environment(launcher)?;
    let mut command = Command::new(find_program("lumen-application-isolation")?);
    command
        .arg("run")
        .arg("--source")
        .arg(repo)
        .arg("--output")
        .arg(output)
        .arg("--")
        .arg(env::current_exe()?)
        .args(command_args(&private, false));
    command
        .env_clear()
        .envs(&environment)
        .env("FONTCONFIG_FILE", fontconfig);
    let status = command.status()?;
    Ok(status)
}

fn record_outcome(
    repo: &std::path::Path,
    output: &std::path::Path,
    (launcher, fontconfig): (&Path, &Path),
    before: &str,
    status: &std::process::ExitStatus,
) -> Result<()> {
    let after = tree_hash(&repo.join("res/lumen-desktop"))?;
    let unchanged = *before == after;
    let revision = Command::new("git")
        .args([
            "-C",
            repo.to_str().ok_or("Source path invalid")?,
            "rev-parse",
            "HEAD",
        ])
        .output()?;
    let revision = String::from_utf8(revision.stdout)?.trim().to_owned();
    let provenance = json!({"sourceRevision":revision,"sourceAssetsSha256":before,"launcherSha256":file_hash(launcher)?,
            "fontConfigSha256":file_hash(fontconfig)?,"fixtureExecutableSha256":file_hash(&env::current_exe()?)?,
            "fixtureSha256":digest([include_bytes!("lib.rs").as_slice(),
                include_bytes!("offscreen.rs").as_slice(),include_bytes!("main.rs").as_slice(),
                include_bytes!("patches.rs").as_slice(),include_bytes!("runtime.rs").as_slice(),
                include_bytes!("boundary.rs").as_slice(),include_bytes!("../fixture.qml").as_slice()].concat()),
            "launcher":launcher,"fontConfig":fontconfig,"exitCode":status.code().unwrap_or(128),
            "sourceUnchanged":unchanged});
    fs::write(
        output.join("offscreen-boundary.json"),
        serde_json::to_vec_pretty(&provenance)?,
    )?;
    fs::write(
        output.join("provenance.json"),
        serde_json::to_vec_pretty(
            &json!({"revision":revision,"exitCode":status.code().unwrap_or(128)}),
        )?,
    )?;
    require(
        unchanged,
        "Fixture source assets changed during private Qt acceptance",
    )?;
    require(
        status.success(),
        &format!("Private Files share menu fixture exited {status}"),
    )?;
    Ok(())
}
mod boundary;
mod offscreen;
pub use offscreen::{acceptance, installed_environment, run_qml};
mod runtime;
