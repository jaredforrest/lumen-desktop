use super::*;

impl Harness {
    pub(super) fn action_assets(&mut self) -> Result<PathBuf> {
        self.launcher_env()?;
        self.start_a11y()?;
        let source = PathBuf::from(
            self.env
                .get("LUMEN_DESKTOP_ASSETS")
                .ok_or("desktop assets")?,
        )
        .join("shell");
        let palette: Value = serde_json::from_slice(&fs::read(
            source
                .parent()
                .ok_or("assets")?
                .join("appearance/palette.json"),
        )?)?;
        let appearance = Path::new(self.env.get("XDG_STATE_HOME").ok_or("state home")?)
            .join("lumen-desktop/appearance.json");
        fs::create_dir_all(appearance.parent().ok_or("appearance parent")?)?;
        save(
            &appearance,
            &json!({"font":palette["font"],"palette":palette["light"],"preferences":{}}),
        )?;
        Ok(source)
    }
}
