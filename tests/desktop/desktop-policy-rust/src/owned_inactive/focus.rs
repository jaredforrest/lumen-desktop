use super::*;
fn control_colors(row: &Value, mode: &str) -> Result<()> {
    let expected = if row["active"] == true {
        ["#ff5f57", "#febc2e", "#28c840"].to_vec()
    } else if mode == "dark" {
        vec!["#555559"]
    } else {
        vec!["#ceced2"]
    };
    for button in row["controls"]
        .as_array()
        .ok_or("Controls were not an array")?
    {
        if button["enabled"] == true {
            need(
                button["color"]
                    .as_str()
                    .is_some_and(|color| expected.contains(&color)),
                format!("Owned control inactive paint mismatch: {button}"),
            )?;
        }
    }
    Ok(())
}
pub(super) struct Presentation {
    pub native: bool,
    pub is_utility: bool,
}
pub(super) fn inspect(
    snapshots: &[Value; 4],
    folder: &Path,
    mode: &str,
    Presentation { native, is_utility }: Presentation,
) -> Result<()> {
    need(
        snapshots
            .iter()
            .filter(|value| value["active"] == true)
            .count()
            == 1,
        format!("Owned key focus was not exclusive: {snapshots:?}"),
    )?;
    for row in snapshots {
        if !row["selectionActive"].is_null() {
            need(
                row["selectionActive"] == row["active"],
                format!("Inactive selection mismatch: {row}"),
            )?;
        }
        need(
            row["selectedPage"] == "Appearance",
            "Settings page changed during focus",
        )?;
        if row["kind"] == "Files" {
            need(
                row["selectedPaths"] == json!([path(&folder.join("Private document.txt"))]),
                "Selected file changed during focus",
            )?;
        }
        if !native {
            control_colors(row, mode)?;
        }
    }
    if is_utility {
        need(
            snapshots[3]["context"]
                == json!({"keyMain":false,"keyUtility":true,"mainFiles":true,"application":"lumen-files",
                        "role":"utility"}),
            format!("Utility key context mismatch: {}", snapshots[3]),
        )?;
    }
    Ok(())
}
pub(super) fn tab(
    ctx: &mut Context,
    kind: &str,
    is_utility: bool,
    keyboard_index: usize,
) -> Result<(Value, Value)> {
    ipc(
        ctx,
        kind,
        "focusControl",
        &[if is_utility { "true" } else { "false" }],
    )?;
    let before = wait("production focused field", || {
        let focus = state(ctx, kind, is_utility)?["focus"].clone();
        Ok(focus["name"]
            .as_str()
            .is_some_and(|name| !name.is_empty())
            .then_some(focus))
    })?;
    ctx.write(keyboard_index, "k 1 15 1\nk 2 15 0\n")?;
    save(
        &ctx.opt.output.join("tab-before.json"),
        &json!({"kind":kind,"utility":is_utility,"focus":before}),
    )?;
    let after = wait("physical Tab changes exact recipient", || {
        let row = state(ctx, kind, is_utility)?;
        let _ = save(&ctx.opt.output.join("tab-after.json"), &row);
        let focus = row["focus"].clone();
        Ok((row["active"] == true
            && focus["name"].as_str().is_some_and(|name| !name.is_empty())
            && focus["name"] != before["name"])
            .then_some(focus))
    })?;
    Ok((before, after))
}
