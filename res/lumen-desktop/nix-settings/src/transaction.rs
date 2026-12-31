use super::repository::{Repository, propagate};
use super::{
    Path, PathBuf, SECTIONS, SettingsResult, Value, asynchronous, build, edit, env, fs, git,
    json_file, lock, normalize_settings, rebuild_system, required_env, run_command, save_desired,
    successful,
};

#[derive(Default)]
struct Progress {
    committed: Option<String>,
    system: Option<PathBuf>,
    replaced: bool,
    candidate_bytes: Vec<u8>,
}
pub(super) fn git_transaction(
    section: &str,
    value: Value,
    application: Option<&str>,
    merge: bool,
    expected: Option<&Value>,
) -> SettingsResult<Value> {
    let _guard = lock()?;
    if !SECTIONS.contains(&section) {
        return Err("Unsupported Nix settings section".into());
    }
    let snapshot = Repository::capture()?;
    let source = &snapshot.source;
    let values = json_file(&build(source)?.join("settings.json"))?;

    let values = edit::update(values, section, value, application, merge, expected)?;
    let candidate = edit::candidate_path(source)?;
    let mut progress = Progress::default();
    let result = progress.install(&candidate, &snapshot, &values, section);
    let _ = fs::remove_file(&candidate);
    let (result, changed) = match result {
        Ok(value) => value,
        Err(error) => {
            progress.rollback(&snapshot)?;
            return Err(error);
        }
    };
    if changed {
        propagate(progress.committed.as_deref())?;
    }
    Ok(result)
}
impl Progress {
    fn install(
        &mut self,
        candidate: &Path,
        snapshot: &Repository,
        values: &Value,
        section: &str,
    ) -> SettingsResult<(Value, bool)> {
        let Repository {
            repo,
            source,
            previous,
            original,
        } = snapshot;
        let _file = edit::write_candidate(candidate, values)?;
        let bundle = build(candidate)?;
        if git(repo, &["rev-parse", "HEAD"])? != *previous
            || fs::read(source).map_err(|e| e.to_string())? != *original
        {
            return Err("Configuration changed during evaluation; retry".into());
        }
        self.candidate_bytes = fs::read(candidate).map_err(|e| e.to_string())?;
        let result = normalize_settings(json_file(&bundle.join("settings.json"))?)?;
        if self.candidate_bytes == *original {
            return Ok((result, false));
        }
        fs::rename(candidate, source).map_err(|e| e.to_string())?;
        self.replaced = true;
        git(repo, &["add", "--", "settings/desktop.nix"])?;
        git(
            repo,
            &[
                "commit",
                "--only",
                "-m",
                &format!("Update desktop setting: {section}"),
                "--",
                "settings/desktop.nix",
            ],
        )?;
        self.committed = Some(git(repo, &["rev-parse", "HEAD"])?);

        let activated = self.activate(source, &result)?;
        Ok((result, activated))
    }
    fn activate(&mut self, source: &Path, result: &Value) -> SettingsResult<bool> {
        if asynchronous() {
            save_desired(
                source,
                result,
                self.committed
                    .as_deref()
                    .ok_or("Missing committed settings revision")?,
            )?;
            let deploy = required_env("LUMEN_NIX_SETTINGS_DEPLOY")?;
            // The committed preference remains authoritative if propagation
            // fails. The worker reports the failure separately and can retry.
            let _ = run_command(&deploy, &["queue"], 10);
            return Ok(false);
        }
        self.system = Some(rebuild_system(source)?);
        let system_path = self
            .system
            .as_ref()
            .and_then(|path| path.to_str())
            .ok_or("Invalid system path")?;
        let previous_system = fs::canonicalize("/run/current-system").map_err(|e| e.to_string())?;
        let pkexec = env::var("LUMEN_NIX_SETTINGS_PKEXEC")
            .unwrap_or_else(|_| "/run/wrappers/bin/pkexec".into());
        successful(
            &pkexec,
            &[
                "/run/current-system/sw/bin/lumen-activate-settings",
                system_path,
                previous_system.to_str().ok_or("Invalid system path")?,
            ],
            300,
        )?;
        Ok(true)
    }
    fn rollback(self, snapshot: &Repository) -> SettingsResult<()> {
        let Repository {
            source,
            repo,
            original,
            ..
        } = snapshot;
        if self
            .system
            .as_ref()
            .is_some_and(|path| fs::canonicalize("/run/current-system").ok().as_ref() == Some(path))
        {
            return Ok(());
        }
        if let Some(commit) = self.committed {
            if git(repo, &["rev-parse", "HEAD"])? != commit
                || fs::read(source).map_err(|e| e.to_string())? != self.candidate_bytes
            {
                return Err(
                    "Configuration changed concurrently; automatic rollback stopped".into(),
                );
            }
            fs::write(source, original).map_err(|e| e.to_string())?;
            git(repo, &["add", "--", "settings/desktop.nix"])?;
            git(
                repo,
                &[
                    "commit",
                    "--only",
                    "-m",
                    "Restore settings after unsuccessful activation",
                    "--",
                    "settings/desktop.nix",
                ],
            )?;
        } else if self.replaced {
            if fs::read(source).map_err(|e| e.to_string())? != self.candidate_bytes {
                return Err("Source changed concurrently; automatic rollback stopped".into());
            }
            fs::write(source, original).map_err(|e| e.to_string())?;
            git(repo, &["reset", "--", "settings/desktop.nix"])?;
        }
        Ok(())
    }
}
