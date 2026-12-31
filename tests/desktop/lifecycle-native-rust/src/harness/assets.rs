use super::*;

pub(super) fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let kind = fs::symlink_metadata(&from)?.file_type();
        if kind.is_dir() {
            copy_tree(&from, &to)?;
        } else if kind.is_symlink() {
            symlink(fs::read_link(&from)?, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to)?;
            let mut mode = fs::metadata(&to)?.permissions();
            mode.set_mode(mode.mode() | 0o200);
            fs::set_permissions(&to, mode)?;
        } else {
            return Err(fail(format!("Unsupported asset: {}", from.display())));
        }
    }
    Ok(())
}
impl Fixture {
    pub(super) fn inject_probe(&self, shell: &Path) -> Result<()> {
        let qml = shell.join("shell.qml");
        let source = fs::read_to_string(&qml)?;
        let split = source
            .rfind('\n')
            .and_then(|_| source.rfind('}'))
            .ok_or("Shell root missing brace")?;
        let mut transformed = source;
        transformed.insert_str(
            split,
            if self.options.scenario == "recovery" {
                include_str!("../../recovery.qml.inc")
            } else if self.options.scenario.starts_with("projection")
                && self.options.scenario != "projection-probe"
            {
                include_str!("../../projection.qml.inc")
            } else if self.options.scenario == "mru" {
                include_str!("../../mru.qml.inc")
            } else if self.options.scenario.starts_with("window-mru")
                || self.options.scenario.starts_with("focus-guard")
            {
                include_str!("../../window-mru.qml.inc")
            } else {
                include_str!("../../lifecycle.qml.inc")
            },
        );
        fs::write(qml, transformed)?;
        Ok(())
    }
    pub(super) fn configure_appearance(&mut self, copied: &Path) -> Result<()> {
        let palette = read(&copied.join("appearance/palette.json"))?;
        let appearance = self.options.output.join("appearance.json");
        save(
            &appearance,
            &json!({"font":palette["font"],"palette":palette["dark"],"preferences":{"mode":"dark",
                        "reduceMotion":true}}),
        )?;
        self.vars.insert(
            "LUMEN_APPEARANCE_STATE".into(),
            appearance.display().to_string(),
        );
        self.vars.insert(
            "GLOBAL_MENU_ENABLED".into(),
            if self.options.scenario == "recovery" {
                "1"
            } else {
                "0"
            }
            .into(),
        );
        self.vars.insert("LUMEN_FILE_SERVICE".into(), "0".into());
        Ok(())
    }
    pub(super) fn install_helpers(&mut self) -> Result<()> {
        let helper = self.options.output.join("helpers");
        fs::create_dir(&helper)?;
        symlink(
            self.sibling("lumen-calendar")?,
            helper.join("lumen-calendar"),
        )?;
        self.prepend_path(&helper)?;
        if self.options.scenario.starts_with("window-mru")
            || self.options.scenario.starts_with("projection")
        {
            symlink(
                self.sibling("desktop-network-diagnose")?,
                helper.join("desktop-network-diagnose"),
            )?;
        }
        Ok(())
    }
    pub(super) fn install_applications(&self) -> Result<()> {
        let applications = PathBuf::from(
            self.vars
                .get("XDG_DATA_HOME")
                .ok_or("Data directory missing")?,
        )
        .join("applications");
        fs::create_dir_all(&applications)?;
        let gapplication = resolve(Path::new("gapplication"), self.vars.get("PATH").unwrap())?;
        fs::write(
            applications.join("org.example.Lifecycle.desktop"),
            format!(
                "[Desktop Entry]\nType=Application\nName=Lifecycle Fixture\nExec={} launch \
                    org.example.Lifecycle\nIcon=application-x-executable\nStartupWMClass=org.example.Lifecycle\n",
                gapplication.display()
            ),
        )?;
        if self.options.scenario == "mru"
            || self.options.scenario.starts_with("window-mru")
            || self.options.scenario.starts_with("projection")
        {
            for suffix in ["A", "B", "C"] {
                let id = format!("org.example.Mru{suffix}");
                fs::write(
                    applications.join(format!("{id}.desktop")),
                    format!(
                        "[Desktop Entry]\nType=Application\nName=MRU Fixture {suffix}\nExec={} launch \
                            {id}\nIcon=application-x-executable\nStartupWMClass={id}\n",
                        gapplication.display()
                    ),
                )?;
            }
        }
        Ok(())
    }
}
