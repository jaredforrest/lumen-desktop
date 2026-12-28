use super::*;

pub(super) fn indicator(
    f: &mut Session,
    accessibility: &Connection,
    shell: &std::path::Path,
    pointer: usize,
    client_pid: u32,
    con_id: u64,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let indicator = state(f, shell)?["bar"]["indicator"].clone();
    click(f, pointer, &indicator, shell, true)?;
    report(f, shell, accessibility, "indicator-report")?;
    checks.push(CHECKS[2]);
    escape(f, shell, client_pid, con_id)?;
    checks.push(CHECKS[3]);
    Ok(())
}

pub(super) fn control_center(
    f: &mut Session,
    accessibility: &Connection,
    shell: &std::path::Path,
    pointer: usize,
) -> Result<(String, OwnedObjectPath)> {
    let controls = state(f, shell)?["bar"]["controls"].clone();
    click(f, pointer, &controls, shell, false)?;
    wait("Control Centre open", 15, || {
        Ok((state(f, shell)?["bar"]["menu"] == "Controls").then_some(()))
    })?;
    let row = wait("actual Control Centre report button", 15, || {
        named(
            accessibility,
            "Capture observations…, PipeWire-visible activity",
            &f.out,
        )
    })?;
    Ok(row)
}

pub(super) fn focus(
    f: &mut Session,
    accessibility: &Connection,
    shell: &std::path::Path,
    client_pid: u32,
    con_id: u64,
    checks: &mut Vec<&'static str>,
    component: &Proxy<'_>,
) -> Result<()> {
    let grabbed: bool = component.call("GrabFocus", &())?;
    ensure(grabbed, "Control Centre row rejected accessibility focus")?;
    wait("Control Centre row focus", 15, || {
        let row = state(f, shell)?["bar"]["row"].clone();
        Ok((!row.is_null() && row["focused"] == true).then_some(()))
    })?;
    f.call("wtype", &["-k", "space"])?;
    report(f, shell, accessibility, "control-centre-report")?;
    checks.push(CHECKS[4]);
    escape(f, shell, client_pid, con_id)?;
    Ok(())
}

pub(super) fn narrow(
    f: &mut Session,
    accessibility: &Connection,
    shell: &std::path::Path,
    pointer: usize,
    client_pid: u32,
    con_id: u64,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    f.ipc("output HEADLESS-1 resolution 640x480")?;
    wait("native narrow bar configure", 15, || {
        Ok((state(f, shell)?["bar"]["headings"]["width"] == 640).then_some(()))
    })?;
    let bar = state(f, shell)?["bar"].clone();
    ensure(
        bar["headings"]["menuEnd"].as_f64().ok_or("Menu end")?
            <= bar["headings"]["statusStart"]
                .as_f64()
                .ok_or("Status start")?
                + 2.,
        "Narrow menu overlaps status area",
    )?;
    ensure(
        bar["indicator"]["x"].as_f64().ok_or("Indicator x")? >= 0.
            && bar["indicator"]["x"].as_f64().ok_or("Indicator x")?
                + bar["indicator"]["w"].as_f64().ok_or("Indicator width")?
                <= 640.,
        "Narrow capture indicator outside output",
    )?;
    let indicator = bar["indicator"].clone();
    click(f, pointer, &indicator, shell, true)?;
    report(f, shell, accessibility, "narrow-report")?;
    checks.push(CHECKS[5]);
    escape(f, shell, client_pid, con_id)?;
    Ok(())
}
