use super::*;

pub(super) fn removed_tab(
    fixture: &Fixture,
    children: &mut Children,
    checks: &mut Vec<String>,
    pointer: usize,
    first: &str,
) -> Result<()> {
    let inactive = fixture.state()?["tabs"]
        .as_array()
        .ok_or("Tabs missing")?
        .iter()
        .find(|v| v["id"] == "first")
        .ok_or("First tab missing")?
        .clone();
    fs::remove_dir_all(first)?;
    let pos = fixture.point("document-tab-first", 0.4, 0.5)?;
    fixture.click(children, pointer, pos)?;
    history_wait(fixture, "failed first tab", |v| {
        v["activeId"] == "first"
            && (v["backendReady"] == false || v["error"].as_str().is_some_and(|s| !s.is_empty()))
    })?;
    let failed = fixture.state()?;
    let first_failed = failed["tabs"]
        .as_array()
        .ok_or("Tabs missing")?
        .iter()
        .find(|v| v["id"] == "first")
        .ok_or("Failed first tab missing")?;
    require(
        failed["path"] == *first && first_failed["history"] == inactive["history"],
        "Failed tab overwrote stored entry stack",
    )?;
    checks.push(
        "Failed tab destination never substitutes prior tab rows or overwrites stored stack"
            .to_owned(),
    );
    Ok(())
}

pub(super) fn replace(
    fixture: &Fixture,
    children: &mut Children,
    pointer: usize,
) -> Result<String> {
    let pos = fixture.point("document-tab-second", 0.4, 0.5)?;
    fixture.click(children, pointer, pos)?;
    history_wait(fixture, "healthy second tab", |v| {
        v["activeId"] == "second" && v["ready"] == true
    })?;
    history_select(fixture)?;
    let selected = fixture.state()?["selection"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .ok_or("Selected file missing")?
        .to_owned();
    let original = PathBuf::from(&selected);
    fs::rename(&original, original.with_file_name("retired-identity.txt"))?;
    fs::write(&original, "synthetic replacement")?;
    Ok(selected)
}

pub(super) fn refresh(fixture: &Fixture, checks: &mut Vec<String>, selected: &str) -> Result<()> {
    fixture.key(&["-k", "F5"])?;
    history_wait(fixture, "identity refresh", |v| v["ready"] == true)?;
    thread::sleep(Duration::from_millis(300));
    require(
        !fixture.state()?["selection"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == selected)),
        "Refresh transferred identity to replacement inode",
    )?;
    checks.push(
        "Refresh never transfers known file identity to replacement at identical path".to_owned(),
    );
    Ok(())
}

pub(super) fn report(fixture: &Fixture, checks: &mut Vec<String>) -> Result<()> {
    let log = fs::read_to_string(fixture.out.join("shell.log"))?;
    require(
        ![
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ]
        .iter()
        .any(|m| log.contains(m)),
        &format!("QML errors: {log}"),
    )?;
    fs::write(
        fixture.out.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"checks":checks,"final":fixture.state()?}),
        )?,
    )?;
    println!("PASS native Files history regression");
    Ok(())
}
