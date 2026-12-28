use super::*;

pub(super) fn copy_text(t: &mut Test, two: &std::path::Path) -> Result<String> {
    t.show(two)?;
    let hash = sha_file(two)?;
    t.menu("Copy Text…")?;
    wait("private OCR input", 12, || {
        Ok(t.records("content.jsonl")?.last().cloned())
    })?;
    let observed = t
        .records("content.jsonl")?
        .last()
        .ok_or("OCR observation")?
        .clone();
    ensure(
        observed["sha256"] == hash
            && observed["path"] != s(two)
            && observed["path"]
                .as_str()
                .is_some_and(|v| v.contains("lumen-preview-snapshots-")),
        "OCR did not read immutable snapshot",
    )?;
    t.key(&["-k", "Escape"])?;
    t.check("Actual OCR menu supplies immutable retained bytes to fixed private helper");
    Ok(hash)
}

pub(super) fn cancel(t: &mut Test) -> Result<(i64, Value)> {
    fs::write(t.f.out.join("hold-content"), "")?;
    let preserved = t.state()?["result"].clone();
    t.menu("Copy Text…")?;
    wait("held content helper", 12, || {
        Ok((t.records("content.jsonl")?.len() == 2).then_some(()))
    })?;
    let helper = t
        .records("content.jsonl")?
        .last()
        .and_then(|r| r["pid"].as_i64())
        .ok_or("helper pid")?;
    t.menu("Cancel Text Recognition")?;
    wait("canceled helper reaped", 12, || {
        Ok((t.state()?["message"] == "Content action canceled"
            && t.state()?["actionBusy"] == false)
            .then_some(()))
    })?;
    Ok((helper, preserved))
}

pub(super) fn verify_cancel(t: &mut Test, preserved: &Value, helper: i64) -> Result<()> {
    ensure(
        !PathBuf::from(format!("/proc/{helper}")).exists()
            && t.state()?["result"]["actionCapability"] == preserved["actionCapability"]
            && Path::new(preserved["resourcePath"].as_str().ok_or("resource path")?).exists(),
        "Canceled helper altered retained preview",
    )?;
    fs::remove_file(t.f.out.join("hold-content"))?;
    t.check("Actual Cancel Text Recognition reaps scoped helper while retaining visible immutable preview");
    Ok(())
}

pub(super) fn extract(t: &mut Test, hash: &str) -> Result<()> {
    t.menu("Lift Subject…")?;
    wait("private extraction input", 12, || {
        Ok((t.records("content.jsonl")?.len() == 3).then_some(()))
    })?;
    ensure(
        t.records("content.jsonl")?
            .last()
            .is_some_and(|r| r["sha256"] == *hash),
        "Extraction read wrong bytes",
    )?;
    t.key(&["-k", "Escape"])?;
    t.check("Actual extraction menu supplies same captured immutable source");
    Ok(())
}
