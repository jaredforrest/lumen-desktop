use super::*;

impl Harness {
    fn prepare_appearance(&mut self) -> Result<PathBuf> {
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
    fn start_action(&mut self) -> Result<PathBuf> {
        self.launcher_env()?;
        self.start_a11y()?;
        let source = self.prepare_appearance()?;
        self.start_sway(false)?;
        let fixture = self.qml(include_str!("../action.qml"), &source)?;
        self.launch(
            &[
                "quickshell".into(),
                "-p".into(),
                fixture.display().to_string(),
            ],
            "shell.log",
        )?;
        let a11y = self.a11y.as_ref().ok_or("AT-SPI")?.clone();
        wait("private production action", || {
            self.find_named(&a11y, "Action sentinel")
        })?;
        Ok(fixture)
    }
}

fn invoke() -> Result<(String, String, bool)> {
    let (name, description, activated) = Python::attach(|py| -> PyResult<_> {
        let gi = py.import("gi")?;
        gi.call_method1("require_version", ("Atspi", "2.0"))?;
        let atspi = py.import("gi.repository.Atspi")?;
        let target = find_action(&atspi)?.ok_or_else(|| {
            pyo3::exceptions::PyRuntimeError::new_err("Production action absent from GI tree")
        })?;
        let action = atspi.getattr("Action")?;
        let name = action
            .call_method1("get_action_name", (&target, 0))?
            .extract::<String>()?;
        let description = action
            .call_method1("get_action_description", (&target, 0))?
            .extract::<String>()?;
        for alias in ["get_name", "get_description"] {
            assert_deprecated_alias(py, &action, &target, alias)?;
        }
        let activated = action
            .call_method1("do_action", (&target, 0))?
            .extract::<bool>()?;
        Ok((name, description, activated))
    })?;
    Ok((name, description, activated))
}

impl Harness {
    pub(super) fn action_metadata(&mut self) -> Result<()> {
        let fixture = self.start_action()?;
        configure_python(Some(&self.opt.atspi), &self.env)?;
        let (name, description, activated) = invoke()?;
        ensure(
            ["press", "click"].contains(&name.to_lowercase().as_str()),
            "Canonical Action name",
        )?;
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
                    "checks":["canonical actual Action name and description warning-strict",
                        "genuine old aliases still raise deprecation","actual production button action once"]}),
        )?;
        Ok(())
    }
}
