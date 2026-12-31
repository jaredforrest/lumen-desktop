use super::*;
impl Native {
    pub(super) fn compositor(&mut self) -> Result<()> {
        fs::write(
            self.out("sway.conf"),
            "output HEADLESS-1 resolution 1440x1000\nxwayland disable\nfor_window [all] floating enable, border \
                pixel 0\n",
        )?;
        let sway = self.options.sway.display().to_string();
        self.launch(
            &sway,
            &[
                "-d",
                "--unsupported-gpu",
                "-c",
                self.out("sway.conf").to_str().ok_or("Sway config path")?,
            ],
            "sway",
            false,
        )?;
        wait("private compositor IPC", || {
            Ok(Path::new("/run/fixture/sway.sock").exists().then_some(()))
        })?;
        let display = wait("private display", || {
            Ok(fs::read_dir("/run/fixture")?
                .filter_map(|row| row.ok().map(|row| row.path()))
                .find(|path| {
                    path.file_name()
                        .is_some_and(|name| name.to_string_lossy().starts_with("wayland-"))
                        && path
                            .metadata()
                            .is_ok_and(|metadata| metadata.file_type().is_socket())
                }))
        })?;
        self.env.insert(
            "WAYLAND_DISPLAY".into(),
            display
                .file_name()
                .ok_or("Display name")?
                .to_string_lossy()
                .into_owned(),
        );
        Ok(())
    }
    pub(super) fn providers(&mut self) -> Result<()> {
        if let Some(manifest) = &self.options.dialog_tools {
            let chooser = lumen_office_workflows::dialogs::start(
                &mut self.env,
                manifest,
                &self.options.output,
            )?;
            self.set_fact("privateChooser", chooser.facts.clone());
            self.chooser = Some(chooser);
        }
        if self.options.copy_export_probe || self.options.history_probe {
            self.start_atspi()?;
        }
        if let (Some(browser), Some(xdg), Some(mime)) = (
            &self.options.pdf_viewer,
            &self.options.xdg_tools,
            &self.options.mime_data,
        ) {
            let helper = env::current_exe()?.with_file_name("office-pdf-viewer");
            let facts = lumen_office_workflows::pdf_viewer::configure(
                &mut self.env,
                browser,
                xdg,
                mime,
                &helper,
            )?;
            self.set_fact("pdfViewer", facts);
        }
        self.keyboard = Some(PhysicalKeyboard::start(
            &self.options.keyboard_tool,
            &self.env,
            &self.out("keyboard.log"),
        )?);
        Ok(())
    }
}
