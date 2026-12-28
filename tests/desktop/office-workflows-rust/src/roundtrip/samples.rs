use super::*;

impl Workflow {
    pub(super) fn versions(&mut self) -> Result<()> {
        for app in ["writer", "sheet", "slides"] {
            let program = self.options.app(app)?.display().to_string();
            self.call(
                &format!("{app}-version"),
                vec![
                    program.clone(),
                    if app == "sheet" {
                        "version".into()
                    } else {
                        "--version".into()
                    },
                ],
                true,
            )?;
            let mut commands = vec![program, "commands".into()];
            if app != "slides" {
                commands.push("--json".into());
            }
            self.call(&format!("{app}-commands"), commands, true)?;
        }
        Ok(())
    }
    pub(super) fn samples(
        &mut self,
        corpus: &corpus::Corpus,
        sources: &mut Paths,
        baseline: &mut Facts,
    ) -> Result<()> {
        for (app, actions) in [
            ("writer", &corpus.writer),
            ("sheet", &corpus.grid),
            ("slides", &corpus.deck),
        ] {
            let extension = Options::extension(app)?;
            let path = self.out(&format!("{app}-source.{extension}"));
            let mut args = vec![self.options.app(app)?.display().to_string(), "run".into()];
            args.extend(Self::action_list(actions)?);
            args.push(if app == "sheet" {
                "--out".into()
            } else {
                "--save".into()
            });
            args.push(path.display().to_string());
            if app == "writer" {
                args.extend(["--author".into(), "Fixture".into()]);
            }
            self.call(&format!("{app}-create"), args, true)?;
            ensure(
                formats::package_kind(&path) == extension,
                format!("{app} source container mismatch"),
            )?;
            let facts = Self::inspect(app, &path)?;
            save(&self.out(&format!("{app}-facts.json")), &facts)?;
            self.capability(
                &format!(
                    "APP-OFFICE-0{}",
                    ["writer", "sheet", "slides"]
                        .iter()
                        .position(|name| name == &app)
                        .ok_or("App index")?
                        + 1
                ),
                &format!("create {extension}"),
                "fixture_verified",
                json!({"facts":self.out(&format!("{app}-facts.json"))}),
            );
            sources.insert(app.into(), path);
            baseline.insert(app.into(), facts);
        }
        Ok(())
    }
    pub(super) fn check_writer(&mut self, baseline: &Facts) -> Result<()> {
        let writer = &baseline["writer"];
        ensure(
            writer["sections"].as_array().is_some_and(|v| v.len() == 2)
                && writer["tables"].as_array().is_some_and(|v| v.len() == 1),
            "Writer section or table corpus missing",
        )?;
        for key in ["media", "stories", "comments", "changes", "links"] {
            ensure(
                nonempty(&writer[key]),
                format!("Writer {key} corpus missing"),
            )?;
        }
        ensure(
            writer["paragraphs"].as_array().is_some_and(|paragraphs| {
                paragraphs.iter().any(|paragraph| {
                    paragraph["runs"]
                        .as_array()
                        .is_some_and(|runs| runs.iter().any(|run| run["format"].get("b").is_some()))
                })
            }),
            "Writer bold run missing",
        )?;
        Ok(())
    }
    pub(super) fn check_sheet(&mut self, baseline: &Facts) -> Result<()> {
        let sheet = &baseline["sheet"];
        ensure(
            sheet["sheets"].as_array().is_some_and(|v| v.len() == 2)
                && nonempty(&sheet["charts"])
                && nonempty(&sheet["names"]),
            "Sheet corpus missing",
        )?;
        ensure(
            nonempty(&sheet["sheets"][0]["filter"])
                && sheet["sheets"][0]["cells"]["F2"]["numberFormat"] == "yyyy-mm-dd"
                && sheet["sheets"][0]["cells"]["E2"]["formula"] == "SUM(B2:B4)",
            "Sheet format/formula corpus missing",
        )?;
        ensure(
            sheet["sheets"][1]["cells"]["B1"]["type"] == "e"
                && sheet["sheets"][1]["cells"]["B1"]["value"] == "#NAME?",
            "Unsupported formula feedback missing",
        )?;
        Ok(())
    }
    pub(super) fn check_slides(&mut self, baseline: &Facts) -> Result<()> {
        let slides = &baseline["slides"];
        ensure(
            slides["slides"].as_array().is_some_and(|v| v.len() == 2)
                && nonempty(&slides["media"])
                && slides["notes"].as_array().is_some_and(|notes| {
                    notes.iter().any(|note| {
                        note.as_str()
                            .is_some_and(|text| text.contains("Synthetic speaker notes"))
                    })
                })
                && nonempty(&slides["slides"][0]["transitions"])
                && nonempty(&slides["fonts"]),
            "Presentation corpus missing",
        )?;
        Ok(())
    }
}
