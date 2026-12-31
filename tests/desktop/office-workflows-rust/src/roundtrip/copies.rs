use super::*;

impl Workflow {
    pub(super) fn make_copies(
        &mut self,
        sources: &Paths,
        baseline: &Facts,
        copies: &mut Paths,
    ) -> Result<()> {
        for app in ["writer", "sheet", "slides"] {
            let source = sources[app].clone();
            let source_hash = formats::digest(&source)?;
            let extension = Options::extension(app)?;
            let copy = self.out(&format!("{app}-copy.{extension}"));
            let edited = self.out(&format!("{app}-edited.{extension}"));
            self.undo_edit(app, &source, &edited, &copy)?;
            Self::assert_source(&source, &source_hash)?;
            ensure(
                formats::package_kind(&copy) == extension,
                "Office copy container mismatch",
            )?;
            ensure(
                Self::inspect(app, &edited)? != baseline[app],
                format!("{app} edit was not observable"),
            )?;
            let facts = Self::inspect(app, &copy)?;
            let diff = formats::differences(&baseline[app], &facts);
            save(
                &self.out(&format!("{app}-roundtrip-differences.json")),
                &json!(diff),
            )?;
            self.capability(
                "WF-OFFICE-01",
                &format!("{extension} edit/save-copy/reopen/undo"),
                if diff.is_empty() {
                    "fixture_verified"
                } else {
                    "degraded"
                },
                json!({"differences":diff,"sourceSha256":source_hash}),
            );
            copies.insert(app.into(), copy);
        }
        Ok(())
    }
    pub(super) fn undo_edit(
        &mut self,
        app: &str,
        source: &Path,
        edited: &Path,
        copy: &Path,
    ) -> Result<()> {
        let edit = match app {
            "writer" => vec![
                ("caret.docEnd".into(), json!({})),
                (
                    "text.insert".into(),
                    json!({"text":" Temporary reversible edit."}),
                ),
            ],
            "sheet" => vec![(
                "cell.set".into(),
                json!({"sheet":"Summary","cell":"C1","input":"Temporary reversible edit"}),
            )],
            "slides" => vec![(
                "slide.notes".into(),
                json!({"index":0,"text":"Temporary reversible edit"}),
            )],
            _ => unreachable!(),
        };
        let mut actions = edit;
        actions.push(("file.saveAs".into(), json!({"path":edited})));
        actions.push(("edit.undo".into(), json!({})));
        let mut args = vec![
            self.options.app(app)?.display().to_string(),
            "run".into(),
            if app == "writer" {
                "--file".into()
            } else {
                "--in".into()
            },
            source.display().to_string(),
        ];
        args.extend(Self::action_list(&actions)?);
        args.push(if app == "sheet" {
            "--out".into()
        } else {
            "--save".into()
        });
        args.push(copy.display().to_string());
        self.call(&format!("{app}-edit-undo"), args, true)?;
        Ok(())
    }
    pub(super) fn exports(
        &mut self,
        sources: &Paths,
        copies: &Paths,
        exports: &mut Facts,
    ) -> Result<()> {
        for (app, phrases) in [
            ("writer", vec!["Workflow heading", "Second section."]),
            ("sheet", vec!["Item", "Amount"]),
            ("slides", vec!["Synthetic title", "Second slide"]),
        ] {
            let before = self.pdf(app, &sources[app], &format!("{app}-export"), &phrases)?;
            let after = self.pdf(app, &copies[app], &format!("{app}-copy-export"), &phrases)?;
            let before_images = before["images"]
                .as_array()
                .ok_or("Original PDF images missing")?
                .iter()
                .map(|path| PathBuf::from(text(path).unwrap_or("")))
                .collect::<Vec<_>>();
            let after_images = after["images"]
                .as_array()
                .ok_or("Copy PDF images missing")?
                .iter()
                .map(|path| PathBuf::from(text(path).unwrap_or("")))
                .collect::<Vec<_>>();
            let differences = rasters::compare_rasters(&before_images, &after_images)?;
            self.capability("APP-OFFICE-05",&format!("{app} PDF export/source preservation"),"fixture_verified",
                json!({"sourceSha256":before["sourceSha256"],"pages":before["pages"],"copyPages":after["pages"],
                        "paintedDifferences":differences}));
            exports.insert(
                app.into(),
                json!({"original":before,"copy":after,"paintedDifferences":differences}),
            );
        }
        Ok(())
    }
}
