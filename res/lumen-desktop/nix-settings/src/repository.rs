use super::{PathBuf, SettingsResult, fs, git, required_env, run_command, runtime};

pub(super) struct Repository {
    pub(super) repo: PathBuf,
    pub(super) source: PathBuf,
    pub(super) previous: String,
    pub(super) original: Vec<u8>,
}
impl Repository {
    pub(super) fn capture() -> SettingsResult<Self> {
        let source = PathBuf::from(required_env("LUMEN_NIX_SETTINGS_SOURCE")?);
        let repo = fs::canonicalize(required_env("LUMEN_NIX_SETTINGS_BUILD_SOURCE")?)
            .map_err(|e| e.to_string())?;
        if fs::canonicalize(&source).map_err(|e| e.to_string())?
            != repo.join("settings/desktop.nix")
        {
            return Err("Settings source is outside the authoritative repository".into());
        }
        if !git(&repo, &["status", "--porcelain"])?.is_empty() {
            return Err(
                "Commit or set aside pending configuration edits before changing Settings".into(),
            );
        }
        let previous = git(&repo, &["rev-parse", "HEAD"])?;
        let original = fs::read(&source).map_err(|e| e.to_string())?;
        Ok(Self {
            repo,
            source,
            previous,
            original,
        })
    }
}
pub(super) fn propagate(committed: Option<&str>) -> SettingsResult<()> {
    let deploy = required_env("LUMEN_NIX_SETTINGS_DEPLOY")?;
    let synced = run_command(&deploy, &["sync"], 65).is_ok_and(|output| output.status.success());
    let marker = runtime()?.join("git-sync-pending");
    if synced {
        let _ = fs::remove_file(marker);
    } else {
        if let Some(commit) = committed {
            fs::write(marker, format!("{commit}\n")).map_err(|e| e.to_string())?;
        }
        let _ = run_command(
            "notify-send",
            &[
                "--app-name=System Settings",
                "--app-icon=preferences-system",
                "Configuration saved locally",
                "GitHub sync is pending; it will retry automatically.",
            ],
            5,
        );
    }
    Ok(())
}
