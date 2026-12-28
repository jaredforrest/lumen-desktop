use super::*;

pub(super) fn clear(
    fixture: &mut Fixture<'_>,
    aa: i64,
    parent_id: i64,
    parent_client: usize,
    dialog_id: i64,
) -> Result<()> {
    // Removing an explicit parent must clear captured protocol ownership.
    fixture.yes(&format!("lumen_pair create {aa} {parent_id}"))?;
    fixture.client(parent_client, "n")?;
    thread::sleep(Duration::from_millis(150));
    if fixture.query("get_version")?["native_window_relationships"] == true {
        wait("explicit parent removal", || {
            Ok(
                (fixture.workspace(dialog_id)? != fixture.workspace(parent_id)?
                    && fixture.required(dialog_id)?["lumen_pair"]["eligible"] == true)
                    .then_some(()),
            )
        })?;
    } else {
        fixture.yes("output HEADLESS-1 resolution 1280x720")?;
    }
    require(
        fixture.workspace(dialog_id)? != fixture.workspace(parent_id)?
            && fixture.required(dialog_id)?["lumen_pair"]["eligible"] == true,
        "Detached dialog still follows former owner",
    )?;
    Ok(())
}

pub(super) fn restore(
    fixture: &mut Fixture<'_>,
    aa: i64,
    parent_id: i64,
    parent_client: usize,
) -> Result<i64> {
    fixture.yes(&format!("lumen_pair leave {parent_id}"))?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    fixture.client(parent_client, "d")?;
    wait("detached dialog closure", || {
        Ok(fixture.app("constraint-dialog")?.is_none().then_some(()))
    })?;
    fixture.yes(&format!("lumen_pair create {aa} {parent_id}"))?;
    fixture.client(parent_client, "f")?;
    let dialog = wait("restored protocol transient", || {
        fixture.app("constraint-dialog")
    })?;
    let dialog_id = id(&dialog)?;
    fixture.client(parent_client, "p")?;
    wait("protocol parent destruction", || {
        Ok(fixture.find(parent_id)?.is_none().then_some(()))
    })?;
    Ok(dialog_id)
}

pub(super) fn close(
    fixture: &mut Fixture<'_>,
    aa: i64,
    parent_client: usize,
    dialog_id: i64,
) -> Result<()> {
    require(
        fixture.workspace(dialog_id)? != fixture.workspace(aa)?
            && fixture.required(aa)?["lumen_pair"]["survivor"] == true,
        "Owner destruction stranded dialog in pair",
    )?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    fixture.yes(&format!("workspace {}", fixture.workspace(dialog_id)?))?;
    require(
        fixture.required(dialog_id)?["visible"] == true,
        "Surviving dialog became unreachable",
    )?;
    fixture.client(parent_client, "d")?;
    wait("surviving dialog closure", || {
        Ok(fixture.app("constraint-dialog")?.is_none().then_some(()))
    })?;
    fixture.close_client(parent_client)?;
    Ok(())
}

pub(super) fn survivor(fixture: &mut Fixture<'_>, aa: i64) -> Result<(usize, i64, String, i64)> {
    let survivor_parent = fixture.launch_client("free", "survivor-dialog-parent.log")?;
    let parent_id = id(&fixture
        .app("constraint-test")?
        .ok_or("Survivor parent missing")?)?;
    let parent_ws = fixture.workspace(parent_id)?;
    fixture.yes(&format!("lumen_pair create {aa} {parent_id}"))?;
    fixture.client(survivor_parent, "f")?;
    let dialog = wait("survivor parent dialog", || {
        fixture.app("constraint-dialog")
    })?;
    let dialog_id = id(&dialog)?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    require(
        fixture.required(parent_id)?["lumen_pair"]["survivor"] == true,
        "Owner did not become survivor",
    )?;
    Ok((survivor_parent, parent_id, parent_ws, dialog_id))
}

pub(super) fn unpair(
    fixture: &mut Fixture<'_>,
    parent_id: i64,
    dialog_id: i64,
    survivor_parent: usize,
    parent_ws: &str,
) -> Result<()> {
    fixture.client(survivor_parent, "p")?;
    wait("survivor parent destruction", || {
        Ok(fixture.find(parent_id)?.is_none().then_some(()))
    })?;
    require(
        fixture.workspace(dialog_id)? == *parent_ws,
        "Survivor dialog did not return to saved workspace",
    )?;
    fixture.yes(&format!("workspace {parent_ws}"))?;
    require(
        fixture.required(dialog_id)?["visible"] == true,
        "Returned survivor dialog is hidden",
    )?;
    fixture.close_client(survivor_parent)?;
    wait("survivor dialog closure", || {
        Ok(fixture.app("constraint-dialog")?.is_none().then_some(()))
    })?;
    Ok(())
}

pub(super) fn reveal(fixture: &mut Fixture<'_>, aa: i64) -> Result<()> {
    let revealed_parent = fixture.launch_client("free", "revealed-parent.log")?;
    let parent_id = id(&fixture
        .app("constraint-test")?
        .ok_or("Revealed parent missing")?)?;
    fixture.yes(&format!("lumen_pair create {aa} {parent_id}"))?;
    fixture.yes("lumen_window show-desktop-on")?;
    fixture.close_client(revealed_parent)?;
    wait("hidden parent destruction", || {
        Ok(fixture.find(parent_id)?.is_none().then_some(()))
    })?;
    require(
        fixture.required(aa)?["fullscreen_mode"] == 1
            && fixture.required(aa)?["lumen_pair"]["survivor"] == true,
        "Hidden owner destruction did not preserve survivor",
    )?;
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    Ok(())
}
