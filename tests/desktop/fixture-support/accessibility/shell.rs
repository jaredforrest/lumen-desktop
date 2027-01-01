use super::*;

impl Harness {
    pub(super) fn qml(&self, template: &str, source: &Path) -> Result<PathBuf> {
        let path = self.opt.output.join("shell.qml");
        fs::write(
            &path,
            template.replace("@@SOURCE@@", &source.display().to_string()),
        )?;
        Ok(path)
    }
    pub(super) fn ipc(&self, fixture: &Path, target: &str, method: &str) -> Result<String> {
        self.call(&[
            "quickshell".into(),
            "-p".into(),
            fixture.display().to_string(),
            "ipc".into(),
            "call".into(),
            target.into(),
            method.into(),
        ])
    }
}
