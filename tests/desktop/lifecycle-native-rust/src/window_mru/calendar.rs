use super::*;

pub(super) fn open_calendar(f: &mut Fixture, restarted_desktop: usize) -> Result<Value> {
    f.ipc("desktop", "calendar", &[])?;
    let calendar = wait("owned Calendar native source focus", || {
        let native = focused(f)?;
        let observed = state(f)?;
        Ok((native["app_id"] == "org.quickshell"
            && native["pid"] == f.processes[restarted_desktop].0.id()
            && observed["nativeFocused"]["kind"] == "native"
            && observed["nativeFocused"]["appId"] == "org.quickshell"
            && observed["nativeFocused"]["conId"] == native["id"])
            .then_some(json!({"native":native,"capture":observed["nativeFocused"]})))
    })?;
    Ok(calendar)
}

pub(super) fn preview(f: &mut Fixture, second: &Value, calendar: &Value) -> Result<(u64, u64)> {
    let decision = select(f)?;
    require(
        decision["nativeCapture"]["conId"] == *second,
        "Owned panel switcher lost exact backing-window target",
    )?;
    require(
        state(f)?["apps"]
            .as_array()
            .is_some_and(|apps| !apps.iter().any(|app| app["appId"] == "org.quickshell")),
        "Owned Calendar source was registered as an external application",
    )?;
    let panel_commits = decision["commits"]
        .as_u64()
        .ok_or("Owned panel commit count")?;
    let panel_serial = state(f)?["nativeSerial"]
        .as_u64()
        .ok_or("Owned panel request serial")?;
    save(
        &f.options
            .output
            .join("window-mru-owned-calendar-source.json"),
        &json!({"source":calendar,"decision":decision,"tree":f.tree()?}),
    )?;
    Ok((panel_commits, panel_serial))
}

pub(super) fn commit(
    f: &mut Fixture,
    second: &Value,
    panel_commits: u64,
    panel_serial: u64,
) -> Result<()> {
    physical(f, "Return")?;
    wait_true(
        "owned Calendar panel switches to exact second backing window once",
        || {
            let observed = state(f)?;
            Ok(focused(f)?["id"] == *second
                && observed["switcher"]["phase"] == "committed"
                && observed["switcher"]["commits"] == panel_commits + 1
                && observed["nativeSerial"] == panel_serial + 1)
        },
    )?;
    Ok(())
}

pub(super) fn close(
    f: &mut Fixture,
    calendar: &Value,
    restarted_desktop: usize,
    second: &Value,
) -> Result<()> {
    // Close this captured panel alone. The owned desktop and observer remain
    // alive for the remaining retired-target cases.
    f.call(
        "swaymsg",
        &[
            &format!(
                "[con_id={}]",
                calendar["native"]["id"]
                    .as_u64()
                    .ok_or("Owned Calendar conID")?
            ),
            "kill",
        ],
    )?;
    wait_true(
        "captured Calendar panel closes without desktop exit",
        || {
            let mut native = Vec::new();
            Fixture::nodes(&f.tree()?, &mut native);
            Ok(!native
                .iter()
                .any(|node| node["id"] == calendar["native"]["id"]))
        },
    )?;
    require(
        f.processes[restarted_desktop].alive()? && focused(f)?["id"] == *second,
        "Closing captured Calendar panel changed exact target or exited desktop",
    )?;
    Ok(())
}
