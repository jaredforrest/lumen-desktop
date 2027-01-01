use super::{
    MetadataExt, Path, PermissionsExt, Value, cleanup_policy, digest, env, fs, hosted, json,
    out_path, parameters, profile_for, release,
};
use super::{
    parser::{execute, profile_loaded},
    records::save_record,
};
pub(super) fn run_profile(operation: &str, output: &str, executable: &str) -> Result<(), String> {
    hosted(&env::vars().collect(), &release()?)?;
    let parser = "/usr/sbin/apparmor_parser";
    let info = fs::metadata(parser).map_err(|error| error.to_string())?;
    if info.uid() != 0 || info.mode() & 0o022 != 0 || info.mode() & 0o111 == 0 {
        return Err("Root-owned runner AppArmor parser required".into());
    }
    let out = out_path(output)?;
    match operation {
        "prepare" => prepare(parser, &out, executable),
        "cleanup" => cleanup(parser, &out),
        _ => Err("Expected prepare or cleanup".into()),
    }
}
fn prepare(parser: &str, out: &Path, executable: &str) -> Result<(), String> {
    let info = fs::metadata(executable).map_err(|error| error.to_string())?;
    if !info.is_file() || info.mode() & 0o111 == 0 {
        return Err("Immutable namespace executable missing".into());
    }
    let (name, text) = profile_for(executable)?;
    let mut record = write_profile(out, executable, &name, &text)?;
    if profile_loaded(&name)? {
        return Err("Refusing to replace a preexisting test profile".into());
    }
    record["attempted"] = json!(true);
    save_record(&out, &record)?;
    execute(parser, "--add", &text)?;
    record["loaded"] = json!(profile_loaded(&name)?);
    save_record(&out, &record)?;
    if record["loaded"] != true {
        return Err("Namespace profile was not loaded".into());
    }
    record["parametersAfter"] = json!(parameters(Path::new("/proc/sys"))?);
    save_record(&out, &record)?;
    if record["parametersAfter"] != record["parametersBefore"] {
        return Err("Global namespace controls changed unexpectedly".into());
    }
    println!("Prepared exact immutable test executable policy; global controls unchanged");
    Ok(())
}
fn write_profile(out: &Path, executable: &str, name: &str, text: &str) -> Result<Value, String> {
    fs::create_dir_all(out.parent().ok_or("Invalid artifact path")?)
        .map_err(|error| error.to_string())?;
    fs::create_dir(&out).map_err(|error| error.to_string())?;
    fs::set_permissions(&out, fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    fs::write(out.join("profile"), &text).map_err(|error| error.to_string())?;
    let before = parameters(Path::new("/proc/sys"))?;
    let record = json!({"profile":name,"executable":executable,
                "executableSha256":digest(&fs::read(executable).map_err(|error| error.to_string())?),
                "profileSha256":digest(text.as_bytes()),"parametersBefore":before,
                "loaded":false,"attempted":false});
    save_record(&out, &record)?;
    Ok(record)
}
fn cleanup(parser: &str, out: &Path) -> Result<(), String> {
    if !out.exists() {
        return Ok(());
    }
    let info = fs::symlink_metadata(&out).map_err(|error| error.to_string())?;
    // SAFETY: getuid takes no arguments and returns the real UID for the profile directory check.
    if !info.is_dir() || info.uid() != unsafe { libc::getuid() } || info.mode() & 0o077 != 0 {
        return Err("Policy artifact ownership changed".into());
    }
    let (mut record, name, text) = verified_record(out)?;
    cleanup_policy(
        &name,
        &text,
        record["attempted"]
            .as_bool()
            .ok_or("Missing attempted state")?,
        profile_loaded,
        |operation, text| execute(parser, operation, text),
    )?;
    record["loaded"] = json!(false);
    record["cleaned"] = json!(true);
    record["parametersAfterCleanup"] = json!(parameters(Path::new("/proc/sys"))?);
    save_record(&out, &record)?;
    if record["parametersAfterCleanup"] != record["parametersBefore"] {
        return Err("Global namespace controls changed during job".into());
    }
    println!("Removed only the test executable policy; global controls unchanged");
    Ok(())
}
fn verified_record(out: &Path) -> Result<(Value, String, String), String> {
    let record: Value = serde_json::from_slice(
        &fs::read(out.join("result.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let executable = record["executable"]
        .as_str()
        .ok_or("Missing saved executable")?;
    let (name, text) = profile_for(executable)?;
    let profile = out.join("profile");
    if name != record["profile"].as_str().unwrap_or("")
        || fs::symlink_metadata(&profile)
            .map_err(|error| error.to_string())?
            .file_type()
            .is_symlink()
        || fs::read_to_string(&profile).map_err(|error| error.to_string())? != text
    {
        return Err("Refusing changed policy cleanup".into());
    }
    Ok((record, name, text))
}
