use super::*;
impl Managed {
    pub(super) fn launch(
        program: &Path,
        args: &[&str],
        values: &BTreeMap<String, String>,
        log: &Path,
    ) -> Result<Self> {
        Ok(Self(isolated::launch(program, args, values, log)?))
    }
}
#[path = "../../fixture-support/controls/child_group.rs"]
mod child_group;

impl Drop for Managed {
    fn drop(&mut self) {
        child_group::stop(&mut self.0, Duration::from_secs(3));
    }
}
pub(super) fn wait<T>(label: &str, probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    isolated::wait_for("Overview lifecycle", label, probe)
}
pub(super) fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &target)?;
        } else if path.is_file() {
            fs::copy(&path, &target)?;
        } else {
            return Err(fail(format!(
                "Unsupported asset in overview fixture: {}",
                path.display()
            )));
        }
    }
    Ok(())
}
