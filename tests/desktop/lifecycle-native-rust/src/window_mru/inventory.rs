use super::*;

pub(super) fn launch_unsupported(f: &mut Fixture) -> Result<(std::path::PathBuf, Value)> {
    let client = f.sibling("lifecycle-client")?;
    let directory = f.options.output.join("unsupported-client");
    fs::create_dir(&directory)?;
    let unsupported = f.launch(
        &client,
        &[
            directory.to_str().ok_or("Client path")?,
            "org.quickshell",
            "--empty-app-id",
        ],
        "unsupported-client.log",
    )?;
    let unsupported_id = wait("unregistered independent native client", || {
        Ok(nodes(f, "")?
            .into_iter()
            .find(|n| n["pid"] == f.processes[unsupported].0.id())
            .map(|n| n["id"].clone()))
    })?;
    Ok((client, unsupported_id))
}

pub(super) fn commit_supported(f: &mut Fixture, source: &Value, target: &Value) -> Result<()> {
    focus(f, source)?;
    wait_true(
        "unsupported group sampled, native source acknowledged",
        || {
            let s = state(f)?;
            Ok(s["nativeCoverageComplete"] == false
                && s["nativeFocused"]["conId"] == *source
                && observation(f)?["inventoryWitness"]["count"] == 6)
        },
    )?;
    let preview = select(f)?;
    require(
        preview["nativeCapture"]["conId"] == *target,
        "Unrelated unsupported group disabled exact native selection",
    )?;
    physical(f, "Return")?;
    wait_true(
        "physical commit with unrelated unsupported group targets exact backing",
        || Ok(focused(f)?["id"] == *target && state(f)?["switcher"]["phase"] == "committed"),
    )?;
    save(
        &f.options.output.join("inventory-positive.json"),
        &json!({"preview":preview,"state":state(f)?,"observation":observation(f)?}),
    )?;
    Ok(())
}

pub(super) fn fallback(f: &mut Fixture, unsupported_id: &Value) -> Result<()> {
    focus(f, unsupported_id)?;
    wait_true("unsupported source explicit", || {
        Ok(observation(f)?["source"]["kind"] == "unsupported")
    })?;
    let fallback = select(f)?;
    require(
        fallback["nativeCapture"].is_null(),
        "Unsupported source acquired native authority",
    )?;
    physical(f, "Escape")?;
    wait_true("fallback preview cancelled", || {
        Ok(state(f)?["switcher"]["visible"] == false)
    })?;
    Ok(())
}

pub(super) fn restore_source(
    f: &mut Fixture,
    source: &Value,
    target: &Value,
) -> Result<(Value, Value)> {
    focus(f, source)?;
    wait_true("native source restored", || {
        Ok(observation(f)?["source"]["conId"] == *source)
    })?;
    let before = observation(f)?;
    let pending = select(f)?;
    require(
        pending["nativeCapture"]["conId"] == *target,
        "Native preview not captured",
    )?;
    Ok((before, pending))
}

pub(super) fn transient_membership(f: &mut Fixture, client: &std::path::Path) -> Result<()> {
    let transient_root = f.options.output.join("transient-unsupported");
    fs::create_dir(&transient_root)?;
    let transient = f.launch(
        client,
        &[
            transient_root.to_str().ok_or("Transient path")?,
            "org.example.InventoryTransient",
            "--empty-app-id",
        ],
        "transient-unsupported.log",
    )?;
    wait_true("transient unrelated membership observed", || {
        Ok(observation(f)?["inventoryWitness"]["count"] == 8)
    })?;
    f.processes[transient].0.kill()?;
    f.processes[transient].0.wait()?;
    Ok(())
}

pub(super) fn restore_inventory(f: &mut Fixture, source: &Value, before: &Value) -> Result<Value> {
    // The held switcher owns exclusive layer focus; GET_TREE can correctly
    // report no focused native container until commit releases that layer.
    f.call(
        "swaymsg",
        &[
            &format!("[con_id={}]", source.as_u64().ok_or("Source identity")?),
            "focus",
        ],
    )?;
    let after = wait(
        "same final inventory with advanced observed revision",
        || {
            let value = observation(f)?;
            Ok((value["inventoryWitness"]["count"] == 6
                && value["inventoryWitness"]["digest"] == before["inventoryWitness"]["digest"]
                && value["inventoryWitness"]["revision"].as_u64()
                    > before["inventoryWitness"]["revision"].as_u64())
            .then_some(value))
        },
    )?;
    Ok(after)
}

pub(super) fn reject_old_preview(
    f: &mut Fixture,
    source: &Value,
    before: &Value,
    after: &Value,
    pending: &Value,
) -> Result<()> {
    let serial = state(f)?["nativeSerial"].clone();
    picker(f, "commit")?;
    wait_true(
        "observed ABA rejects old native preview without fallback",
        || {
            Ok(state(f)?["switcher"]["phase"] == "cancelled"
                && state(f)?["nativeSerial"].as_u64() == serial.as_u64().map(|v| v + 1))
        },
    )?;
    require(
        focused(f)?["id"] == *source,
        "Refused old inventory activated another target",
    )?;
    save(
        &f.options.output.join("inventory-aba.json"),
        &json!({"before":before,"after":after,"pending":pending,"state":state(f)?}),
    )?;
    Ok(())
}

pub(super) fn retry(f: &mut Fixture, target: &Value) -> Result<()> {
    select(f)?;
    physical(f, "Return")?;
    wait_true(
        "fresh preview after ABA still activates captured native target",
        || Ok(focused(f)?["id"] == *target && state(f)?["switcher"]["phase"] == "committed"),
    )?;
    Ok(())
}
