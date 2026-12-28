use super::*;
fn ipc(qml: &Path, method: &str, vars: &BTreeMap<String, String>) -> Result<String> {
    let quickshell = resolve("quickshell", vars)?;
    command(
        &quickshell,
        &[
            "-p",
            &qml.display().to_string(),
            "ipc",
            "call",
            "ownershipAudit",
            method,
        ],
        vars,
    )
}
pub(super) fn state(qml: &Path, out: &Path, vars: &BTreeMap<String, String>) -> Result<Value> {
    let value: Value = serde_json::from_str(&ipc(qml, "state", vars)?)?;
    save_json(&out.join("last-state.json"), &value)?;
    Ok(value)
}
pub(super) fn ready(value: &Value, key: &str) -> bool {
    value[key].as_bool() == Some(true)
}
fn property(value: &Value, key: &str, expected: &str) -> bool {
    value[key].as_str() == Some(expected)
}
fn no_main(value: &Value) -> bool {
    value["main"].as_str() == Some("")
}
struct Probe<'a> {
    qml: &'a Path,
    out: &'a Path,
    vars: &'a Environment,
}
impl Probe<'_> {
    fn check(&self, method: &str) -> Result<()> {
        ipc(self.qml, method, self.vars).map(|_| ())
    }
    fn wait_state(&self, label: &str, pred: &dyn Fn(&Value) -> bool) -> Result<Value> {
        wait(label, || {
            let v = state(self.qml, self.out, self.vars)?;
            Ok(pred(&v).then_some(v))
        })
    }
}
pub(super) fn verify(qml: &Path, out: &Path, vars: &Environment, full_shell: bool) -> Result<()> {
    let probe = Probe { qml, out, vars };
    probe.preview(full_shell)?;
    probe.inspector()?;
    probe.unrelated(full_shell)?;
    probe.second()?;
    let closed = probe.close()?;
    let result = json!({"passed":true,"checks":[
        "Owned Files main document reference stays independent of Quick Look and inspector key focus",
        "Document New Tab command from key utility targets associated Files instance",
        "Another application clears owned key recipient without discarding main association",
        "Second Files document and returning utility choose explicit owning instance",
        "Closing main invalidates association"],"final":closed});
    save_json(&out.join("result.json"), &result)?;
    println!("PASS owned main/utility context");
    Ok(())
}
impl Probe<'_> {
    fn preview(&self, full_shell: bool) -> Result<()> {
        self.check("firstFocus")?;
        let first = self.wait_state("first focus", &|v| property(v, "key", "first"))?;
        require(
            property(&first, "main", "first"),
            "First main association missing",
        )?;
        self.check("previewFocus")?;
        let preview = self.wait_state("preview focus", &|v| {
            ready(v, "previewActive") && property(v, "key", "preview")
        })?;
        require(
            property(&preview, "main", "first") && property(&preview, "role", "utility"),
            "Preview lost first main association",
        )?;
        if full_shell {
            self.wait_state("Files group", &|v| property(v, "group", "lumen-files"))?;
        }
        Ok(())
    }
    fn inspector(&self) -> Result<()> {
        self.check("commandNewTab")?;
        let tab = self.wait_state("new tab", &|v| v["firstTabs"].as_i64() == Some(2))?;
        require(
            tab["secondTabs"].as_i64() == Some(1),
            "New tab went to second window",
        )?;
        self.check("infoFocus")?;
        let info = self.wait_state("inspector focus", &|v| {
            ready(v, "infoActive") && property(v, "key", "info")
        })?;
        require(
            property(&info, "main", "first") && property(&info, "menuTarget", "first"),
            "Inspector lost first owner",
        )?;
        Ok(())
    }
    fn unrelated(&self, full_shell: bool) -> Result<()> {
        self.check("otherFocus")?;
        let other = self.wait_state("unrelated focus", &|v| {
            ready(v, "otherActive") && property(v, "key", "")
        })?;
        require(
            property(&other, "main", "first"),
            "Unrelated focus discarded main",
        )?;
        if full_shell {
            let group = other["filesGroupTitles"]
                .as_array()
                .ok_or("No Files group titles")?;
            require(
                group.iter().any(|v| v == "Quick Look") && group.iter().any(|v| v == "File Info"),
                "Utilities missing from Files group",
            )?;
        }
        Ok(())
    }
    fn second(&self) -> Result<()> {
        self.check("secondFocus")?;
        let second = self.wait_state("second focus", &|v| property(v, "key", "second"))?;
        require(
            property(&second, "main", "second"),
            "Second main association missing",
        )?;
        self.check("secondInfoFocus")?;
        let second_info =
            self.wait_state("second inspector", &|v| property(v, "key", "secondInfo"))?;
        require(
            property(&second_info, "main", "second")
                && property(&second_info, "menuTarget", "second"),
            "Second inspector lost owner",
        )?;
        self.check("previewFocus")?;
        let returned = self.wait_state("returned preview", &|v| property(v, "key", "preview"))?;
        require(
            property(&returned, "main", "first") && property(&returned, "menuTarget", "first"),
            "Returned preview lost first owner",
        )?;
        Ok(())
    }
    fn close(&self) -> Result<Value> {
        self.check("closeFirst")?;
        let closed = self.wait_state("closed first", &no_main)?;
        require(
            property(&closed, "app", ""),
            "Closed main retained application",
        )?;
        Ok(closed)
    }
}
