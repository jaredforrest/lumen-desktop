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

impl Harness {
    pub(super) fn launch_action(&mut self, source: &std::path::Path) -> Result<PathBuf> {
        self.start_sway(false)?;
        let fixture = self.qml(include_str!("../action.qml"), source)?;
        self.launch(
            &[
                "quickshell".into(),
                "-p".into(),
                fixture.display().to_string(),
            ],
            "shell.log",
        )?;
        Ok(fixture)
    }
}

impl Harness {
    pub(super) fn action_labels(
        &mut self,
        a11y: &Connection,
        target: &(String, String),
    ) -> Result<(String, String)> {
        let name: String = self.rt.block_on(async {
            let proxy = Proxy::new(
                a11y,
                target.0.as_str(),
                target.1.as_str(),
                "org.a11y.atspi.Action",
            )
            .await?;
            proxy.call("GetName", &(0_i32,)).await
        })?;
        let description: String = self.rt.block_on(async {
            let proxy = Proxy::new(
                a11y,
                target.0.as_str(),
                target.1.as_str(),
                "org.a11y.atspi.Action",
            )
            .await?;
            proxy.call("GetDescription", &(0_i32,)).await
        })?;
        Ok((name, description))
    }
}

impl Harness {
    pub(super) fn action_metadata(&mut self) -> Result<()> {
        let source = self.action_assets()?;
        let fixture = self.launch_action(&source)?;
        let a11y = self.a11y.as_ref().ok_or("AT-SPI")?.clone();
        let target = wait("private production action", || {
            self.find_named(&a11y, "Action sentinel")
        })?;
        let (name, description) = self.action_labels(&a11y, &target)?;
        ensure(
            ["press", "click"].contains(&name.to_lowercase().as_str()),
            "Canonical Action name",
        )?;
        let activated: bool = self.rt.block_on(async {
            let proxy = Proxy::new(
                &a11y,
                target.0.as_str(),
                target.1.as_str(),
                "org.a11y.atspi.Action",
            )
            .await?;
            proxy.call("DoAction", &(0_i32,)).await
        })?;
        ensure(activated, "Canonical Action refused")?;
        wait("exact private action once", || {
            Ok((self.ipc(&fixture, "metadata", "count")? == "1").then_some(()))
        })?;
        let proof: Value = serde_json::from_slice(&fs::read(
            self.opt.atspi.join("share/action-alias-proof.json"),
        )?)?;
        save(
            &self.opt.output.join("result.json"),
            &json!({"passed":true,"name":name,"description":description,"proof":proof,
                    "checks":["canonical actual Action name and description","actual production button action once"]}),
        )?;
        Ok(())
    }
}
