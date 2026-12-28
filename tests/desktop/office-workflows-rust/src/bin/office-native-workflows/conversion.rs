use super::*;
impl Native {
    pub(super) fn convert_copy(&mut self, expected: &Value, original: &str) -> Result<()> {
        self.copy_open_export("odt")?;
        self.copy_warning()?;
        self.copy_click("Continue", &["p", "r"])?;
        let node = self.chooser()?;
        let target = self.out("explicit-converted-copy.odt");
        self.picker_choose(&node, &target, false)?;
        wait("consented ODT copy", || Ok(target.is_file().then_some(())))?;
        self.copy_same(&expected, &original)?;
        ensure(
            formats::package_kind(&target) == "odt",
            "Converted output is not ODT",
        )?;
        let mut archive = zip::ZipArchive::new(File::open(&target)?)?;
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("content.xml")?, &mut xml)?;
        let text = roxmltree::Document::parse(&xml)?
            .descendants()
            .filter_map(|node| node.text())
            .collect::<String>();
        ensure(
            text.contains("Unsaved copy export ownership marker")
                && text.contains("Revision while conversion is held"),
            "Converted ODT omitted unsaved content",
        )?;
        self.set_fact("convertedCopy", json!({"sha256":sha(&target)?,"text":text}));
        self.checks.push(
            "Consented ODT copy publishes parsed content while preserving dirty working document"
                .into(),
        );
        Ok(())
    }
    pub(super) fn cancel_lossy_save(
        &mut self,
        expected: &Value,
        original: &str,
    ) -> Result<PathBuf> {
        self.key(&["-k", "F12"])?;
        let node = self.chooser()?;
        let save_target = self.out("converted-save-as.odt");
        self.picker_choose(&node, &save_target, false)?;
        self.copy_warning()?;
        self.copy_click("Cancel", &["p", "r"])?;
        wait("post-picker conversion Cancel", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.copy_same(&expected, &original)?;
        ensure(!save_target.exists(), "Cancelled Save As published output")?;
        self.checks.push(
            "Lossy Save As requires second captured decision and Cancel leaves no output".into(),
        );
        Ok(save_target)
    }
    pub(super) fn changed_destination(
        &mut self,
        save_target: &Path,
        expected: &Value,
        original: &str,
    ) -> Result<()> {
        self.key(&["-k", "F12"])?;
        let node = self.chooser()?;
        self.picker_choose(&node, &save_target, false)?;
        self.copy_warning()?;
        fs::write(&save_target, b"Newer independently created output")?;
        self.copy_click("Continue", &["p", "r"])?;
        wait("changed destination warning retires", || {
            Ok(self.app_ui()?["dialog"].is_null().then_some(()))
        })?;
        self.copy_same(&expected, &original)?;
        ensure(
            fs::read(&save_target)? == b"Newer independently created output"
                && self.app_ui()?["status"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("confirmed output"),
            "Newly created destination was overwritten",
        )?;
        self.checks
            .push("Destination created during confirmation cannot be silently overwritten".into());
        fs::remove_file(&save_target)?;
        Ok(())
    }
    pub(super) fn confirm_conversion(&mut self, save_target: &Path, original: &str) -> Result<()> {
        self.key(&["-k", "F12"])?;
        let node = self.chooser()?;
        self.picker_choose(&node, &save_target, false)?;
        self.copy_warning()?;
        self.copy_click("Continue", &["p", "r"])?;
        wait("confirmed Save As active path", || {
            Ok(
                (self.control_command("file.info")?["path"] == save_target.display().to_string())
                    .then_some(()),
            )
        })?;
        ensure(
            sha(&self.source)? == original
                && save_target.is_file()
                && self.control_command("file.info")?["dirty"] == false
                && formats::package_kind(&save_target) == "odt",
            "Valid converted Save As failed active-path policy",
        )?;
        self.checks
            .push("Valid captured Save As publishes conversion and adopts clean saved path".into());
        Ok(())
    }
}
