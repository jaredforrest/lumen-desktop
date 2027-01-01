use super::*;

pub(super) fn compositor(o: &Options, f: &mut Session) -> Result<usize> {
    let pointer = single_output::start(f, &f.out.clone(), &o.sway, &o.pointer)?;
    wait("actual compositor virtual pointer registration", 15, || {
        Ok(fs::read_to_string(f.out.join("sway.log"))?
            .contains("adding virtual pointer: '0:0:wlr_virtual_pointer_v1'")
            .then_some(()))
    })?;
    Ok(pointer)
}

pub(super) fn launch_client(f: &mut Session, shell: &std::path::Path) -> Result<(u32, u64)> {
    f.launch("quickshell", &["-p", &s(shell)], "shell.log", false)?;
    let client_qml = f.out.join("client.qml");
    fs::write(&client_qml, CLIENT_QML)?;
    let client_index = f.launch("quickshell", &["-p", &s(&client_qml)], "client.log", false)?;
    let client_pid = f.child_pid(client_index);
    let owned = wait("exact private return window", 15, || client(f, client_pid))?;
    let con_id = owned["id"].as_u64().ok_or("Return conId missing")?;
    f.ipc(&format!("[con_id={con_id}] focus"))?;
    wait("native return focus", 15, || {
        Ok(client(f, client_pid)?
            .filter(|v| v["focused"] == true)
            .map(|_| ()))
    })?;
    Ok((client_pid, con_id))
}

pub(super) fn empty_bar(
    f: &mut Session,
    shell: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    let empty = wait("real empty graph UI", 15, || {
        let value = state(f, shell)?;
        Ok((value["ready"] == true
            && available(&value)
            && value["capture"]["rows"]
                .as_array()
                .is_some_and(Vec::is_empty))
        .then_some(value))
    })?;
    ensure(
        empty["bar"]["indicator"]["visible"] != true,
        "Capture dot visible on empty graph",
    )?;
    checks.push(CHECKS[0]);
    Ok(())
}

pub(super) fn link(
    f: &mut Session,
    graph: &mut Graph,
    shell: &std::path::Path,
    checks: &mut Vec<&'static str>,
) -> Result<()> {
    graph.link()?;
    wait("actual linked graph dot", 15, || {
        let value = state(f, shell)?;
        Ok((available(&value)
            && value["capture"]["rows"]
                .as_array()
                .is_some_and(|rows| rows.len() == 1)
            && value["bar"]["indicator"]["visible"] == true)
            .then_some(()))
    })?;
    ensure(
        state(f, shell)?["capture"]["rows"][0]["kind"] == "audio-input",
        "Wrong capture kind",
    )?;
    checks.push(CHECKS[1]);
    Ok(())
}

#[path = "../../fixture-support/single_output.rs"]
mod single_output;
