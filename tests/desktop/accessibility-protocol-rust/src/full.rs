use super::*;
impl Fixture {
    pub(super) fn run_full_shell(&mut self) -> Result<()> {
        let documents = self.prepare_documents()?;
        self.start_desktop()?;
        self.settings()?;
        self.desktop_ipc("files", &[documents.to_str().ok_or("documents path")?])?;
        check("owned Files fixture", || {
            Ok(self.desktop_ipc("filesStatus", &[])?["path"] == documents.display().to_string())
        })?;
        let view = self.must("Files view", false)?;
        ensure(view.role == "combo box", "Files view selector role")?;
        self.focus(&view.reference)?;
        self.keys(&["-k", "Tab"])?;
        check("Files real keyboard traversal", || {
            Ok(self.tree()?.iter().any(|r| r.focused))
        })?;
        self.tree_artifact("owned-windows-tree.json")?;
        Ok(())
    }

    fn prepare_documents(&mut self) -> Result<PathBuf> {
        self.ipc("close")?;
        let documents = self.output("Documents");
        fs::create_dir(&documents)?;
        fs::write(
            documents.join("example.txt"),
            "Accessibility fixture document",
        )?;
        self.env.insert(
            "LUMEN_SEARCH_ROOTS".into(),
            json!([documents.display().to_string()]).to_string(),
        );
        Ok(documents)
    }
    fn start_desktop(&mut self) -> Result<()> {
        let bin = self.output("bin");
        fs::create_dir(&bin)?;
        symlink(env::current_exe()?, bin.join("lumen-calendar"))?;
        self.env.insert(
            "PATH".into(),
            format!(
                "{}:{}",
                bin.display(),
                self.env.get("PATH").unwrap_or(&String::new())
            ),
        );
        let qs = self.o.quickshell.clone();
        let src = self.source.clone();
        self.start(
            &[
                qs.to_str().ok_or("quickshell path")?,
                "-p",
                src.to_str().ok_or("source path")?,
            ],
            "desktop.log",
        )?;
        check("full owned desktop", || {
            Ok(self.desktop_ipc("status", &[])?["screens"]
                .as_array()
                .is_some_and(|a| !a.is_empty()))
        })?;
        Ok(())
    }
    fn settings(&mut self) -> Result<()> {
        self.desktop_ipc("settings", &["Appearance"])?;
        let search = self.must("Search settings", false)?;
        ensure(
            ["text", "entry"].contains(&search.role.as_str()),
            "Settings search role",
        )?;
        self.focus(&search.reference)?;
        self.edit(&search.reference, "appearance")?;
        ensure(
            self.text(&search.reference)? == "appearance",
            "Settings editable text",
        )?;
        self.edit(&search.reference, "")?;
        Ok(())
    }
}
