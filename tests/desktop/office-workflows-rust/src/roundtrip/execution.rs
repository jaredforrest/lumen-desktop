use super::*;

impl Workflow {
    pub(super) fn execute(&mut self, report: &mut Value) -> Result<()> {
        let corpus = corpus::create()?;
        fs::write(self.out("synthetic.png"), corpus.image)?;
        self.versions()?;
        let mut sources = BTreeMap::<String, PathBuf>::new();
        let mut baseline = BTreeMap::<String, Value>::new();
        let mut copies = BTreeMap::<String, PathBuf>::new();
        let mut exports = BTreeMap::<String, Value>::new();
        self.samples(&corpus, &mut sources, &mut baseline)?;
        self.check_writer(&baseline)?;
        self.check_sheet(&baseline)?;
        self.check_slides(&baseline)?;
        self.capability(
            "APP-OFFICE-02",
            "unknown formula feedback",
            "fixture_verified",
            json!({"cell":"Summary!B1","value":"#NAME?"}),
        );
        self.make_copies(&sources, &baseline, &mut copies)?;
        self.exports(&sources, &copies, &mut exports)?;
        self.writer_conversion(&sources, &baseline)?;
        self.sheet_conversion(&sources)?;
        self.slides_conversion(&sources)?;
        self.record_pending();
        report["harnessPassed"] = json!(true);
        report["exports"] = json!(exports);
        report["formatFacts"] = json!(baseline);
        report["sourceHashes"] = json!(
            sources
                .iter()
                .map(|(app, path)| Ok((app.clone(), formats::digest(path)?)))
                .collect::<Result<BTreeMap<_, _>>>()?
        );
        report["fixtureModules"] = json!(fixture_modules()?);
        Ok(())
    }
    fn record_pending(&mut self) {
        for (id, action) in [
            (
                "APP-OFFICE-04",
                "GUI template/recent/recovery and save conflict lifecycle",
            ),
            (
                "APP-OFFICE-05",
                "GUI format warning cancel and print-dialog acceptance",
            ),
            (
                "APP-OFFICE-06",
                "collaboration and versions; separate from file synchronization",
            ),
            (
                "APP-OFFICE-07",
                "interactive PDF selection/search/rotation/annotation/forms/signatures",
            ),
            (
                "WF-OFFICE-01",
                "GUI open/edit/save/unsaved close and killed-process recovery",
            ),
            ("APP-OFFICE-03", "interactive presenter view"),
        ] {
            self.capability(id, action, "not_yet_verified", json!({}));
        }
    }
}

fn fixture_modules() -> Result<BTreeMap<String, String>> {
    let module_root = Path::new("/source/tests/desktop/office-workflows-rust");
    let mut modules = BTreeMap::new();
    for name in [
        "src/main.rs",
        "src/lib.rs",
        "src/control.rs",
        "src/corpus.rs",
        "src/dialogs.rs",
        "src/formats.rs",
        "src/live.rs",
        "src/rasters.rs",
        "corpus.json",
        "synthetic.png",
    ] {
        let path = module_root.join(name);
        modules.insert(
            path.strip_prefix("/source")?.display().to_string(),
            formats::digest(&path)?,
        );
    }
    let isolation = Path::new("/source/tests/desktop/application-isolation/src/main.rs");
    modules.insert(
        isolation.strip_prefix("/source")?.display().to_string(),
        formats::digest(isolation)?,
    );
    modules.extend(lumen_office_workflows::fixture_sources()?);
    Ok(modules)
}
