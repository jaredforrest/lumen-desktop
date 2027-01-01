//! Explicit immutable dependencies, clean-source provenance and private application boundary.
use crate::{Result, fail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod options;
pub use options::{Options, Workflow};

fn immutable(path: &Path, directory: bool) -> Result<PathBuf> {
    let canonical = path.canonicalize()?;
    if !canonical.starts_with("/nix/store")
        || if directory {
            !canonical.is_dir()
        } else {
            !canonical.is_file()
        }
    {
        return Err(fail(format!(
            "Provide an existing immutable dependency: {}",
            path.display()
        )));
    }
    Ok(canonical)
}
pub fn validate_inside(output: &Path) -> Result<()> {
    if env::current_dir()? != Path::new("/source")
        || output != Path::new("/artifacts")
        || env::var("HOME").ok().as_deref() != Some("/home/fixture")
        || env::var("XDG_RUNTIME_DIR").ok().as_deref() != Some("/run/fixture")
        || crate::session::real_uid() == 0
    {
        return Err(fail(
            "Private application boundary required before internal entry",
        ));
    }
    let init = fs::metadata("/proc/1/status")?;
    use std::os::unix::fs::MetadataExt;
    if init.uid() != crate::session::real_uid() {
        return Err(fail(
            "Private application boundary required before internal entry",
        ));
    }
    let status = fs::read_to_string("/proc/self/status")?;
    for expected in [
        "CapEff:\t0000000000000000",
        "CapBnd:\t0000000000000000",
        "NoNewPrivs:\t1",
    ] {
        if !status.contains(expected) {
            return Err(fail("Private application capabilities were not dropped"));
        }
    }
    Ok(())
}
fn check(program: &str, args: &[&str], cwd: &Path) -> Result<String> {
    let output = Command::new(program).args(args).current_dir(cwd).output()?;
    if !output.status.success() {
        return Err(fail(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}
fn hash(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}
fn source_files(
    directory: &Path,
    repo: &Path,
    records: &mut BTreeMap<String, String>,
) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == "target") {
                continue;
            }
            source_files(&path, repo, records)?;
        } else if path.is_file() {
            records.insert(path.strip_prefix(repo)?.display().to_string(), hash(&path)?);
        }
    }
    Ok(())
}
pub fn source_provenance(repo: &Path, options: &Options, exit_code: i32) -> Result<Value> {
    let revision = check("git", &["rev-parse", "HEAD"], repo)?;
    let dirty = check("git", &["status", "--porcelain"], repo)?;
    if !dirty.is_empty() {
        return Err(fail("Freeze application fixture source before acceptance"));
    }
    let mut sources = BTreeMap::new();
    for folder in [
        "tests/desktop/browser-workflows-rust",
        "tests/desktop/application_fixture",
    ] {
        let directory = repo.join(folder);
        if directory.exists() {
            source_files(&directory, repo, &mut sources)?;
        }
    }
    Ok(
        json!({"revision":revision,"sources":sources,"dependencies":options.dependency_manifest(),
                "workflow":options.workflow.as_str(),"effects":options.effects,"portalTools":options.portal_tools,
                "exitCode":exit_code}),
    )
}
pub fn launcher_environment(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let output = Command::new(launcher).arg("--print-env0").output()?;
    if !output.status.success() {
        return Err(fail("Launcher environment failed"));
    }
    let mut values = BTreeMap::new();
    for entry in output.stdout.split(|byte| *byte == 0) {
        if let Some(i) = entry.iter().position(|byte| *byte == b'=') {
            values.insert(
                String::from_utf8(entry[..i].to_vec())?,
                String::from_utf8(entry[i + 1..].to_vec())?,
            );
        }
    }
    Ok(values)
}
pub fn find_immutable_tool(name: &str, path: &str) -> Result<PathBuf> {
    for dir in path.split(':') {
        let candidate = Path::new(dir).join(name);
        if candidate.is_file() {
            return immutable(&candidate, false);
        }
    }
    Err(fail(format!(
        "Run within pinned nix develop runtime; missing immutable {name}"
    )))
}
pub fn run_outer(options: &Options) -> Result<i32> {
    let repo = env::current_dir()?;
    let mut provenance = source_provenance(&repo, options, -1)?;
    fs::create_dir(&options.output)?;
    let environment = launcher_environment(&options.launcher)?;
    for name in ["dbus-daemon", "grim", "wtype"] {
        find_immutable_tool(name, environment.get("PATH").ok_or("launcher PATH")?)?;
    }
    let boundary = find_immutable_tool(
        "lumen-application-isolation",
        environment.get("PATH").ok_or("launcher PATH")?,
    )?;
    let executable = immutable(&env::current_exe()?, false)?;
    let mut command = Command::new(boundary);
    command
        .arg("run")
        .arg("--source")
        .arg(&repo)
        .arg("--output")
        .arg(&options.output);
    if options.effects {
        command.arg("--software-graphics");
    }
    command
        .arg("--")
        .arg(executable)
        .args(options.child_args())
        .env_clear()
        .envs(&environment);
    let result = command.status()?;
    let code = result.code().unwrap_or(1);
    provenance["exitCode"] = json!(code);
    fs::write(
        options.output.join("source-provenance.json"),
        serde_json::to_vec_pretty(&provenance)?,
    )?;
    Ok(code)
}
