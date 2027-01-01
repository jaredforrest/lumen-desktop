use super::*;

impl Harness {
    pub(super) fn start_speech(
        &mut self,
        tool: &std::path::Path,
        dispatcher: &std::path::Path,
    ) -> Result<Value> {
        let speech: Value = serde_json::from_str(&self.call(&[
            tool.display().to_string(),
            "configure".into(),
            self.opt.output.display().to_string(),
            dispatcher.display().to_string(),
        ])?)?;
        self.env.insert(
            "SPEECHD_ADDRESS".into(),
            speech["address"].as_str().ok_or("speech address")?.into(),
        );
        let speech_command = speech["command"]
            .as_array()
            .ok_or("speech command")?
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .ok_or_else(|| fail("speech command token"))
                    .map(str::to_string)
            })
            .collect::<Result<Vec<_>>>()?;
        let saved_path = self.env.insert(
            "PATH".into(),
            speech["emptyBin"]
                .as_str()
                .ok_or("empty speech PATH")?
                .into(),
        );
        self.launch(&speech_command, "speech.log")?;
        if let Some(path) = saved_path {
            self.env.insert("PATH".into(), path);
        }
        wait("private speech socket", || {
            Ok(Path::new(speech["socket"].as_str().ok_or("speech socket")?)
                .exists()
                .then_some(()))
        })?;
        Ok(speech)
    }
}

impl Harness {
    pub(super) fn schemas(
        &mut self,
        orca: &std::path::Path,
        schema_compiler: &std::path::Path,
    ) -> Result<()> {
        let schemas = self.opt.output.join("schemas");
        fs::create_dir(&schemas)?;
        let xml = scan_xml(orca)?;
        fs::copy(&xml, schemas.join(xml.file_name().ok_or("schema name")?))?;
        fs::write(
            schemas.join("fixture.gschema.override"),
            "[org.gnome.Orca.Braille]\nenabled=false\n[org.gnome.Orca.Sound]\nenabled=false\n\
                [org.gnome.Orca.Speech]\nsynthesizer='observer'\n",
        )?;
        self.call(&[
            schema_compiler.display().to_string(),
            schemas.display().to_string(),
        ])?;
        self.env
            .insert("GSETTINGS_SCHEMA_DIR".into(), schemas.display().to_string());
        Ok(())
    }
}

impl Harness {
    pub(super) fn prepare_reader(
        &mut self,
        reader_command: &Option<PathBuf>,
        source: &std::path::Path,
    ) -> Result<(PathBuf, PathBuf)> {
        self.reader_sway(reader_command.as_deref())?;
        let installed_modal = fs::read_to_string(source.join("SessionOptions.qml"))?;
        let execute_action = concat!(
            "if(!executeActions){visible=false;return;}",
            "\n  error=\"\";worker.command=commands[action];worker.running=true;",
        );
        ensure(
            installed_modal.matches(execute_action).count() == 1,
            "Review the installed session action guard before simulating failure",
        )?;
        let modal = self.opt.output.join("SessionOptions.qml");
        fs::write(
            &modal,
            format!(
                "import \"file:{}\"\n{}",
                source.display(),
                installed_modal.replace(execute_action, "error='Simulated restart failure';",),
            ),
        )?;
        let fixture = self.qml(include_str!("../../reader.qml"), source)?;
        Ok((modal, fixture))
    }
}

impl Harness {
    pub(super) fn manifest(
        &mut self,
        ReaderTools {
            orca,
            dispatcher,
            reader_command,
            lock_client,
            ..
        }: &ReaderTools,
        source: &std::path::Path,
        modal: &std::path::Path,
        fixture: &std::path::Path,
    ) -> Result<()> {
        let installed = [
            "AppLauncher.qml",
            "LauncherSearch.qml",
            "LauncherFilters.qml",
            "LauncherResults.qml",
            "LauncherPreview.qml",
            "NotificationCentre.qml",
            "NotificationCard.qml",
            "SessionOptions.qml",
            "StatusMessage.qml",
            "DialogButton.qml",
        ]
        .into_iter()
        .map(|name| {
            Ok((
                name.to_string(),
                json!({"path":source.join(name),"sha256":hash(&source.join(name))?}),
            ))
        })
        .collect::<Result<serde_json::Map<String, Value>>>()?;
        let command_proof = if let Some(path) = reader_command {
            Some(json!({"path":path,"wrapperSha256":hash(path)?}))
        } else {
            None
        };
        save(
            &self.opt.output.join("runtime-manifest.json"),
            &json!({"launcher":self.opt.launcher,"launcherSha256":hash(&self.opt.launcher)?,
                "fixtureSha256":hash(fixture)?,"simulatedModalSha256":hash(modal)?,
                "installedComponents":installed,"providers":"Synthetic application and notification providers; \
                session action failure simulated with execution disabled","reader":orca,
                "readerCommand":command_proof,"lockClient":lock_client,"atspi":self.opt.atspi,
                "dispatcher":dispatcher,"namespace":"Private PID, mount/proc, user and network namespaces"}),
        )?;
        Ok(())
    }
}
