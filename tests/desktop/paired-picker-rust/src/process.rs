use super::*;
impl Children {
    pub(super) fn launch(
        &mut self,
        program: &Path,
        args: &[&str],
        values: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<()> {
        self.0.push(isolated::launch(program, args, values, log)?);
        Ok(())
    }
}
#[path = "../../fixture-support/group_cleanup.rs"]
mod group_cleanup;

impl Drop for Children {
    fn drop(&mut self) {
        group_cleanup::stop(&mut self.0, Duration::from_secs(3));
    }
}
pub(super) fn wait<T>(label: &str, probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    isolated::wait_for("Paired picker", label, probe)
}
pub(super) fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for row in fs::read_dir(source)? {
        let row = row?;
        let from = row.path();
        let to = target.join(row.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
pub(super) fn call(
    program: &Path,
    args: &[&str],
    values: &BTreeMap<String, String>,
) -> Result<String> {
    let output = Command::new("timeout")
        .arg("5s")
        .arg(program)
        .args(args)
        .env_clear()
        .envs(values)
        .output()?;
    require(
        output.status.success(),
        format!(
            "{} {:?} failed: {}",
            program.display(),
            args,
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}
