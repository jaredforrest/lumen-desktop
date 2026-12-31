use super::*;

fn redacted(fixture: &Fixture) -> Result<Value> {
    let value = fixture.snapshot()?;
    require(
        value["previewsVisible"] == false,
        "Locked previews remain visible",
    )?;
    for row in value["rows"]
        .as_array()
        .ok_or("Missing notification rows")?
    {
        require(
            row["image"].as_str().unwrap_or("").is_empty()
                && row["icon"].as_str().unwrap_or("").is_empty()
                && row["actions"].as_array().is_some_and(Vec::is_empty),
            "Locked notification retained media or actions",
        )?;
    }
    let body = value.to_string();
    require(
        !["Private subject", "Private body", "Private action"]
            .iter()
            .any(|text| body.contains(text)),
        "Locked notification leaked content",
    )?;
    Ok(value)
}
fn frames(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(BufReader::new(File::open(path)?)
        .lines()
        .filter_map(|line| line.ok().and_then(|text| serde_json::from_str(&text).ok()))
        .collect())
}
fn state_frame(fixture: &Fixture, values: &[Value]) -> Result<Value> {
    let tool = fixture
        .options
        .frame_tool
        .as_ref()
        .ok_or("Missing frame tool")?;
    Ok(serde_json::from_str(&call_input(
        &path(tool),
        &[],
        &fixture.vars,
        serde_json::to_string(values)?.as_bytes(),
    )?)?)
}
fn lock(fixture: &mut Fixture) -> Result<usize> {
    let client = path(
        fixture
            .options
            .lock_client
            .as_ref()
            .ok_or("Missing lock client")?,
    );
    let id = fixture.start(
        &format!("protocol-lock-{}.log", fixture.children.0.len()),
        &client,
        &[],
        true,
    )?;
    wait("native lock", || {
        Ok((fixture.snapshot()?["lock"] == json!({"known":true,"locked":true})).then_some(()))
    })?;
    Ok(id)
}
fn unlock(fixture: &mut Fixture, index: usize) -> Result<()> {
    fixture.children.0[index]
        .stdin
        .as_mut()
        .ok_or("Lock client stdin closed")?
        .write_all(b"u\n")?;
    fixture.children.0[index]
        .stdin
        .as_mut()
        .ok_or("Lock client stdin closed")?
        .flush()?;
    require(
        fixture.children.0[index].wait()?.success(),
        "Lock client failed",
    )?;
    wait("native unlock", || {
        Ok((fixture.snapshot()?["lock"] == json!({"known":true,"locked":false})).then_some(()))
    })?;
    Ok(())
}
fn ui(fixture: &Fixture) -> Result<Value> {
    fixture.ui("notificationAudit")
}
fn sensitive(value: &Value) -> bool {
    let text = value.to_string();
    ["Private subject", "Private body", "Private action"]
        .iter()
        .any(|marker| text.contains(marker))
}
pub fn run(fixture: &mut Fixture) -> Result<()> {
    let (helper, old_frame) = redaction::check(fixture)?;
    policy::check(fixture, &helper)?;
    restart::check(fixture, &helper, old_frame)?;
    save(
        &fixture.options.output.join("result.json"),
        &json!({"passed":true,"checks":["real native session-lock acquire and unlock",
                    "production lock view and fallback client","abandoned lock remains protected",
                    "subject body images and action transport redaction","protected original retained history",
                    "UI accessible label and painted redacted card","always constrained by host lock policy",
                    "never hides while unlocked","transport owner restart clears stale UI",
                    "native disconnect fails closed and fresh reconnect restores authority"]}),
    )?;
    Ok(())
}
mod policy;
mod redaction;
mod restart;
