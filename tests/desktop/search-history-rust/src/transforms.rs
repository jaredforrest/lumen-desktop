use super::*;
fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn transform(path: &Path, old: &str, new: &str, reason: &str) -> Result<Value> {
    let original = fs::read_to_string(path)?;
    let count = original.matches(old).count();
    require(
        count == 1,
        format!("Expected exactly one {old:?} in {}", path.display()),
    )?;
    let modified = original.replacen(old, new, 1);
    require(
        modified.replacen(new, old, 1) == original,
        "Fixture transformation not reversible",
    )?;
    fs::write(path, &modified)?;
    Ok(
        json!({"path":path,"reason":reason,"originalSha256":sha256(original.as_bytes()),
                "modifiedSha256":sha256(modified.as_bytes()),"originalMatchCount":1,"roundtrip":true}),
    )
}
fn package_share() -> Result<PathBuf> {
    Ok(env::current_exe()?
        .parent()
        .ok_or("Fixture bin missing")?
        .parent()
        .ok_or("Fixture prefix missing")?
        .join("share/lumen-search-history-fixture"))
}
pub(super) fn shell(source: &Path) -> Result<Vec<Value>> {
    let mut transforms = Vec::new();
    transforms.push(transform(&source.join("MenuBar.qml"),"function launcherStatus() {return \
        lazyLauncher.get()?.status() || null;}","function launcherStatus() {return lazyLauncher.get()?.status() || \
        null;}\n    function historyAuditLauncher() {return launcherPanel;}","Read-only accessor to the actual nested \
        popup launcher")?);
    let shell_path = source.join("shell.qml");
    let original = fs::read_to_string(&shell_path)?;
    let (head, tail) = original.rsplit_once('}').ok_or("Shell root missing")?;
    let addition = fs::read_to_string(package_share()?.join("audit.fragment.qml"))?;
    let modified = format!("{head}{addition}}}{tail}");
    require(
        modified.replacen(&addition, "", 1) == original,
        "Shell audit not reversible",
    )?;
    fs::write(&shell_path, &modified)?;
    transforms.push(json!({"path":shell_path,"reason":"Append read-only launcher/history/settings introspection",
                "originalSha256":sha256(original.as_bytes()),"modifiedSha256":sha256(modified.as_bytes()),
                "roundtrip":true}));
    Ok(transforms)
}
pub(super) fn router_source(options: &Options) -> Result<(String, String, String, String)> {
    let invocation = fs::read_to_string(&options.app_launcher)?;
    let router_re = Regex::new(r"(/nix/store/[^\s]+/bin/lumen-shell-ipc)")?;
    let router_path = router_re
        .captures(&invocation)
        .ok_or("Installed launcher router missing")?
        .get(1)
        .ok_or("Router capture")?
        .as_str()
        .to_owned();
    let router_text = fs::read_to_string(&router_path)?;
    let systemctl_re = Regex::new(r"--systemctl (/nix/store/[^ ]+/bin/systemctl)")?;
    let systemctl_path = systemctl_re
        .captures(&router_text)
        .ok_or("Installed systemctl locator missing")?
        .get(1)
        .ok_or("Locator capture")?
        .as_str()
        .to_owned();
    require(
        router_text.matches("--systemctl ").count() == 1,
        "Installed router changed locator count",
    )?;
    Ok((invocation, router_path, router_text, systemctl_path))
}
pub(super) fn redirect(
    out: &Path,
    router_text: &str,
    systemctl_path: &str,
    transforms: &mut Vec<Value>,
) -> Result<PathBuf> {
    let locator = out.join("systemctl-private");
    symlink(env::current_exe()?, &locator)?;
    let router = out.join("shell-ipc");
    fs::write(&router, router_text)?;
    transforms.push(transform(
        &router,
        systemctl_path,
        &locator.display().to_string(),
        "Exact installed router systemctl locator only",
    )?);
    fs::set_permissions(&router, fs::Permissions::from_mode(0o700))?;
    Ok(router)
}
pub(super) fn launcher(
    out: &Path,
    invocation: &str,
    router_path: &str,
    router: &Path,
    transforms: &mut Vec<Value>,
) -> Result<PathBuf> {
    let fallback = out.join("fallback-observer");
    symlink(env::current_exe()?, &fallback)?;
    let entry = out.join("app-launcher");
    fs::write(&entry, invocation)?;
    transforms.push(transform(
        &entry,
        router_path,
        &router.display().to_string(),
        "Installed launcher dispatch path points at isolated exact router",
    )?);
    let fallback_path = Regex::new(r"(/nix/store/[^\s]+/bin/rofi)")?
        .captures(invocation)
        .ok_or("Installed fallback missing")?
        .get(1)
        .ok_or("Fallback capture")?
        .as_str()
        .to_owned();
    transforms.push(transform(
        &entry,
        &fallback_path,
        &fallback.display().to_string(),
        "Only fallback application replaced by argument observer",
    )?);
    fs::set_permissions(&entry, fs::Permissions::from_mode(0o700))?;
    Ok(entry)
}
pub(super) fn history(
    source: &Path,
    assets_source: &Path,
    vars: &mut Environment,
    transforms: &mut Vec<Value>,
) -> Result<serde_json::Map<String, Value>> {
    let mut history_hashes = serde_json::Map::new();
    for name in [
        "AppLauncher.qml",
        "LauncherSearch.qml",
        "LauncherFilters.qml",
        "LauncherResults.qml",
        "LauncherPreview.qml",
        "SearchHistoryState.qml",
    ] {
        let copied = fs::read(source.join(name))?;
        let installed = fs::read(assets_source.join("shell").join(name))?;
        require(
            copied == installed,
            format!("Installed {name} changed before test"),
        )?;
        history_hashes.insert(name.into(), json!(sha256(&copied)));
    }
    let history_bin = resolve("lumen-search-history", vars)?;
    vars.insert(
        "LUMEN_SEARCH_HISTORY_BACKEND".into(),
        history_bin.display().to_string(),
    );
    let replacement = format!(
        "{},\"transport\"",
        serde_json::to_string(&env::current_exe()?.display().to_string())?
    );
    transforms.push(transform(&source.join("SearchHistoryState.qml"),"\"lumen-search-history\"",&replacement,
            "Exact history transport gate delays only an original captured record; Rust backend unmodified")?);
    Ok(history_hashes)
}
