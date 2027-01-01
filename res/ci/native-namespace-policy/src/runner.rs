use super::{
    BTreeMap, Command, MetadataExt, Path, PermissionsExt, env, fs, hosted, json, out_path,
    parameters, release,
};
use super::{profile::run_profile, records::save_record};
pub(super) fn for_each_profile(
    mut action: impl FnMut(&str, &str) -> Result<(), String>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    for (name, executable) in [
        ("bwrap", env!("LUMEN_BWRAP_BIN")),
        ("unshare", env!("LUMEN_UNSHARE_BIN")),
    ] {
        let result = fs::canonicalize(executable)
            .map_err(|error| error.to_string())
            .and_then(|path| action(name, path.to_str().ok_or("Invalid immutable executable")?));
        if let Err(error) = result {
            errors.push(format!("{name}: {error}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

pub fn run(operation: &str, output: &str) -> Result<(), String> {
    hosted(&env::vars().collect(), &release()?)?;
    let out = out_path(output)?;
    match operation {
        "prepare" => prepare(&out),
        "cleanup" => cleanup(&out),
        _ => Err("Expected prepare or cleanup".into()),
    }
}
fn prepare(out: &Path) -> Result<(), String> {
    fs::create_dir_all(out.parent().ok_or("Invalid artifact path")?)
        .map_err(|error| error.to_string())?;
    fs::create_dir(&out).map_err(|error| error.to_string())?;
    fs::set_permissions(&out, fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    let before = parameters(Path::new("/proc/sys"))?;
    for_each_profile(|name, executable| {
        run_profile(
            "prepare",
            out.join(name).to_str().ok_or("Invalid policy artifact")?,
            executable,
        )
    })?;
    probe(out, before)
}
fn probe(out: &Path, before: BTreeMap<String, Option<String>>) -> Result<(), String> {
    let source = env::current_dir().map_err(|error| error.to_string())?;
    let probe = out.join("isolation-probe");
    let status = Command::new(env!("LUMEN_TIMEOUT_BIN"))
        .args(["60", env!("LUMEN_ISOLATION_BIN"), "probe", "--source"])
        .arg(source)
        .arg("--output")
        .arg(probe)
        .status()
        .map_err(|error| error.to_string())?;
    let after = parameters(Path::new("/proc/sys"))?;
    save_record(
        &out,
        &json!({"profiles":["bwrap","unshare"],"parametersBefore":before,"parametersAfter":after,
                "isolationProbePassed":status.success()}),
    )?;
    if before != after {
        return Err("Global namespace controls changed during real isolation probe".into());
    }
    if !status.success() {
        return Err(format!("Actual namespace isolation probe failed: {status}"));
    }
    println!(
        "Actual default and private-PTY isolation probes passed under exact executable policies"
    );
    Ok(())
}
fn cleanup(out: &Path) -> Result<(), String> {
    if !out.exists() {
        return Ok(());
    }
    let info = fs::symlink_metadata(&out).map_err(|error| error.to_string())?;
    // SAFETY: getuid takes no arguments and returns the real UID for the private runtime check.
    if !info.is_dir() || info.uid() != unsafe { libc::getuid() } || info.mode() & 0o077 != 0 {
        return Err("Policy artifact ownership changed".into());
    }
    // Always attempt both removals, even if one saved profile was damaged.
    for_each_profile(|name, executable| {
        run_profile(
            "cleanup",
            out.join(name).to_str().ok_or("Invalid policy artifact")?,
            executable,
        )
    })
}
