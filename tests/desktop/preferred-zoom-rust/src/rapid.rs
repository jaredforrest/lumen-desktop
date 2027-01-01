use super::*;

pub(super) fn commands(f: &mut Fixture, before: &Value) -> Result<()> {
    let mut trace = Vec::new();
    for command in ["zoom", "fill", "restore"] {
        f.ipc(&format!("{}lumen_window {command}", f.identity))?;
        trace.push(json!({"command":command,"timeNs":monotonic_ns()?,"native":f.node()?}));
        save(
            &f.opt.output.join("rapid-transcript.json"),
            &json!({"original":before,"steps":trace}),
        )?;
    }
    fs::write(
        f.opt.output.join("rapid-client-after.json"),
        f.invoke("state", &[])?,
    )?;
    wait(
        "rapid placement preserves original restore after client commits",
        || Ok((Fixture::saved(&f.node()?) == *before && f.agreement()?).then_some(())),
    )?;
    f.record(
        json!({"case":"rapid Zoom Fill Restore preserves original after commits","steps":trace}),
    );
    Ok(())
}

fn signal_owner(f: &mut Fixture, signal: i32) -> Result<()> {
    let owner = &mut f.processes[f.owner_index.ok_or("Owner missing")?].0;
    let pid = i32::try_from(owner.id())?;
    ensure(pid > 1 && i64::from(pid) == f.owner_pid && owner.try_wait()?.is_none(), "Owner exited")?;
    // SAFETY: The positive PID belongs to our unreaped subject, checked
    // immediately before each STOP and CONT without another waiter.
    if unsafe { libc::kill(pid, signal) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

pub(super) fn paused_owner(f: &mut Fixture) -> Result<()> {
    f.action("fill")?;
    ensure(f.node()?["pid"] == f.owner_pid, "Owner changed")?;
    signal_owner(f, libc::SIGSTOP)?;
    let target = (|| -> Result<(Value, Value)> {
        f.ipc(&format!("{}lumen_window restore", f.identity))?;
        let restore = f.node()?;
        f.ipc(&format!(
            "{}resize set width 540 px height 400 px",
            f.identity
        ))?;
        Ok((restore, Fixture::saved(&f.node()?)))
    })();
    signal_owner(f, libc::SIGCONT)?;
    let (restore, latest) = target?;
    wait(
        "latest native target survives older restore acknowledgement",
        || Ok((Fixture::saved(&f.node()?) == latest && f.agreement()?).then_some(())),
    )?;
    f.record(json!({"case":"new native resize survives stale restore acknowledgement","restore":restore,"latest":latest,
                "received":f.state()?}));
    Ok(())
}

pub(super) fn client_fill(f: &mut Fixture) -> Result<(String, (i64, i64))> {
    f.invoke("showClient", &["true"])?;
    let resizable = wait("ordinary Qt client", || f.resize_subject())?;
    let resize_id = integer(&resizable["id"])?;
    let resize_identity = format!("[con_id={resize_id} pid={}] ", f.owner_pid);
    let original_client = Fixture::client(&resizable);
    f.ipc(&format!("{resize_identity}lumen_window fill"))?;
    wait("ordinary client Fill receipt", || {
        let state = f.state()?;
        let current = f.resize_subject()?.ok_or("Resize subject missing")?;
        Ok(((
            integer(&state["clientWidth"])?,
            integer(&state["clientHeight"])?,
        ) == Fixture::client(&current))
        .then_some(()))
    })?;
    Ok((resize_identity, original_client))
}

pub(super) fn client_restore(
    f: &mut Fixture,
    resize_identity: &str,
    original_client: &(i64, i64),
) -> Result<()> {
    f.ipc(&format!("{resize_identity}lumen_window restore"))?;
    wait("ordinary client restore receipt", || {
        let state = f.state()?;
        Ok((f
            .resize_subject()?
            .as_ref()
            .is_some_and(|n| Fixture::client(n) == *original_client)
            && (
                integer(&state["clientWidth"])?,
                integer(&state["clientHeight"])?,
            ) == *original_client)
            .then_some(()))
    })?;
    Ok(())
}

pub(super) fn client_resize(f: &mut Fixture) -> Result<()> {
    f.invoke("resizeClient", &["520", "360"])?;
    wait(
        "ordinary client self-resize after restore acknowledgement",
        || {
            Ok((f
                .resize_subject()?
                .as_ref()
                .is_some_and(|n| Fixture::client(n) == (520, 360)))
            .then_some(()))
        },
    )?;
    f.record(json!({"case":"client self-resize remains supported after restore acknowledgement",
                "window":f.resize_subject()?}));
    f.invoke("showClient", &["false"])?;
    wait("ordinary client unmaps", || {
        Ok(f.resize_subject()?.is_none().then_some(()))
    })?;
    f.before = f.reset()?;
    Ok(())
}
