use super::*;

pub(super) fn pending_saves(
    root: &Path,
    call: &dyn Fn(&[&str]) -> Result<std::process::Output>,
    start: std::time::Instant,
) -> Result<()> {
    let saved = call(&["patch", "appearance", r#"{"accent":"green"}"#])?;
    require(
        saved.status.success(),
        &format!(
            "Async save failed: {}",
            String::from_utf8_lossy(&saved.stdout)
        ),
    )?;
    println!(
        "First validated asynchronous save returned in {:?}",
        start.elapsed()
    );
    require(
        root.join("queued").exists(),
        "Save did not queue propagation",
    )?;
    let read: Value = serde_json::from_slice(&call(&["read"])?.stdout)?;
    require(
        read["appearance"]["accent"] == "green",
        "A new reader lost the saved preference before deployment",
    )?;
    let second = call(&["patch", "appearance", r#"{"mode":"dark"}"#])?;
    require(second.status.success(), "Second pending save failed")?;
    let read: Value = serde_json::from_slice(&call(&["read"])?.stdout)?;
    require(
        read["appearance"]["accent"] == "green" && read["appearance"]["mode"] == "dark",
        "Queued save lost an earlier unapplied preference",
    )?;
    Ok(())
}

pub(super) fn failure_cases(
    root: &Path,
    source: &std::path::Path,
    call: &dyn Fn(&[&str]) -> Result<std::process::Output>,
) -> Result<()> {
    let before = fs::read(source)?;
    require(
        !call(&["patch", "appearance", r#"{"accent":"invalid"}"#])?
            .status
            .success(),
        "Invalid async save accepted",
    )?;
    require(
        fs::read(source)? == before,
        "Invalid async save changed source",
    )?;
    fs::write(root.join("queue-failure"), "fail")?;
    require(
        call(&["patch", "appearance", r#"{"accent":"orange"}"#])?
            .status
            .success(),
        "Worker startup failure lost a committed save",
    )?;
    let read: Value = serde_json::from_slice(&call(&["read"])?.stdout)?;
    require(
        read["appearance"]["accent"] == "orange",
        "Worker failure reverted the saved preference",
    )?;
    Ok(())
}

pub(super) fn replacement(
    source: &std::path::Path,
    baseline: &Value,
    call: &dyn Fn(&[&str]) -> Result<std::process::Output>,
) -> Result<()> {
    // Cache is a projection of exact source bytes, never a competing authority.
    fs::write(source, "{}\n")?;
    let read: Value = serde_json::from_slice(&call(&["read"])?.stdout)?;
    require(
        read == *baseline,
        "Source replacement left a stale settings projection active",
    )?;
    Ok(())
}

fn initialize_repository(repo: &Path) -> Result<()> {
    for args in [
        vec!["init", "-b", "main"],
        vec!["config", "user.name", "Fixture"],
        vec!["config", "user.email", "fixture@example.invalid"],
        vec!["add", "."],
        vec!["commit", "-m", "baseline"],
    ] {
        require(
            Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(args)
                .output()?
                .status
                .success(),
            "Fixture Git initialization failed",
        )?;
    }
    Ok(())
}
pub(super) fn asynchronous_contract(
    runtime: &Path,
    root: &Path,
    initial: &Path,
    builder: &Path,
) -> Result<()> {
    let repo = root.join("repo");
    fs::create_dir_all(repo.join("settings"))?;
    let source = repo.join("settings/desktop.nix");
    fs::copy(initial, &source)?;
    initialize_repository(&repo)?;
    let active = root.join("installed.json");
    let baseline = invoke(runtime, root, initial, builder, &["read"])?;
    fs::write(&active, baseline.to_string())?;
    let call = |args: &[&str]| -> Result<std::process::Output> {
        let mut launch = Command::new(runtime);
        launch
            .args(args)
            .env("XDG_RUNTIME_DIR", root.join("async-runtime"))
            .env("XDG_STATE_HOME", root.join("async-state"));
        launch
            .env("LUMEN_NIX_SETTINGS_SOURCE", &source)
            .env("LUMEN_NIX_SETTINGS_BUILDER", builder)
            .env("LUMEN_NIX_SETTINGS_ACTIVE", &active)
            .env("LUMEN_NIX_SETTINGS_DEPLOY", env::current_exe()?)
            .env("LUMEN_NIX_SETTINGS_BUILD_SOURCE", &repo)
            .env("LUMEN_NIX_SETTINGS_ASYNC", "1")
            .env("LUMEN_QUEUE_PROOF", root.join("queued"))
            .env("LUMEN_QUEUE_FAILURE_FILE", root.join("queue-failure"));
        Ok(launch.output()?)
    };
    let start = std::time::Instant::now();
    pending_saves(root, &call, start)?;

    failure_cases(root, &source, &call)?;

    replacement(&source, &baseline, &call)?;

    println!(
        "PASS asynchronous saves queue without rebuilding, remain readable across processes and retain successive \
            edits ({:?})",
        start.elapsed()
    );
    Ok(())
}
