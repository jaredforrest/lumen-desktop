use super::*;

pub fn producer(label: &str) -> Result<()> {
    use std::collections::HashMap;
    use zbus::zvariant::Value as BusValue;
    let connection = Connection::session()?;
    let proxy = Proxy::new(
        &connection,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )?;
    let mut signals = proxy.receive_signal("ActionInvoked")?;
    let hints: HashMap<&str, BusValue<'_>> = HashMap::new();
    let id: u32 = proxy.call(
        "Notify",
        &(
            "Recovery producer",
            0u32,
            "",
            label,
            "Synthetic recovery body",
            vec!["default", "Open"],
            hints,
            0i32,
        ),
    )?;
    println!(
        "{}",
        json!({"ready":id,"sender":connection.unique_name().map(|n|n.to_string()).unwrap_or_default()})
    );
    std::io::stdout().flush()?;
    for signal in &mut signals {
        let (notification, action): (u32, String) = signal.body().deserialize()?;
        if notification == id {
            println!("{}", json!({"action":action,"id":id}));
            std::io::stdout().flush()?;
        }
    }
    Ok(())
}
fn ui(fixture: &Fixture) -> Result<Value> {
    let value = fixture.ui("recoveryAudit")?;
    save(&fixture.options.output.join("last-ui.json"), &value)?;
    Ok(value)
}
fn ipc(fixture: &Fixture, method: &str, args: &[&str]) -> Result<String> {
    fixture.ipc("recoveryAudit", method, args)
}
fn signals(path: &Path) -> Result<Vec<Value>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(BufReader::new(File::open(path)?)
        .lines()
        .filter_map(|line| line.ok().and_then(|text| serde_json::from_str(&text).ok()))
        .collect())
}
fn actions(path: &Path) -> Result<Vec<Value>> {
    Ok(signals(path)?
        .into_iter()
        .filter(|value| value.get("action").is_some())
        .collect())
}
fn producer_process(fixture: &mut Fixture, label: &str, index: usize) -> Result<(usize, PathBuf)> {
    let log = fixture.options.output.join(format!("producer-{index}.log"));
    let current = path(&env::current_exe()?);
    let process = fixture.start(
        &format!("producer-{index}.log"),
        &current,
        &["producer", label],
        false,
    )?;
    wait("producer ready", || {
        Ok(signals(&log)?
            .iter()
            .any(|value| value.get("ready").is_some())
            .then_some(()))
    })?;
    Ok((process, log))
}
fn child_watcher(fixture: &Fixture, ui_index: usize) -> Result<Option<i32>> {
    let parent = fixture.children.0[ui_index].id() as i32;
    let helper = fixture
        .vars
        .get("LUMEN_NOTIFICATION_HELPER")
        .ok_or("Missing helper")?
        .as_bytes();
    let mut found = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(pid) = name.to_string_lossy().parse::<i32>().ok() else {
            continue;
        };
        let Ok(bytes) = fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let arguments: Vec<&[u8]> = bytes.split(|byte| *byte == 0).collect();
        if !arguments.contains(&helper) || !arguments.contains(&b"watch".as_slice()) {
            continue;
        }
        let Ok(status) = fs::read_to_string(entry.path().join("status")) else {
            continue;
        };
        let ppid = status
            .lines()
            .find_map(|line| line.strip_prefix("PPid:"))
            .and_then(|value| value.trim().parse::<i32>().ok());
        if ppid == Some(parent) {
            found.push(pid);
        }
    }
    require(
        found.len() <= 1,
        format!("Multiple owned notification watchers: {found:?}"),
    )?;
    Ok(found.into_iter().next())
}
fn watcher_gone(pid: i32) -> bool {
    let path = PathBuf::from(format!("/proc/{pid}/status"));
    match fs::read_to_string(path) {
        Ok(text) => text.contains("\nState:\tZ"),
        Err(_) => true,
    }
}
fn crash(fixture: &mut Fixture, index: usize) -> Result<()> {
    fixture.children.signal(index, libc::SIGKILL);
    fixture.children.0[index].wait()?;
    Ok(())
}
fn probe(fixture: &Fixture, layout: &Value) -> Result<()> {
    let before = ui(fixture)?["probes"]
        .as_i64()
        .ok_or("Missing probe count")?;
    ipc(fixture, "focusProbe", &[])?;
    call(
        "swaymsg",
        &["[title=\"Recovery notification\"]", "focus"],
        &fixture.vars,
    )?;
    call("wtype", &["-k", "space"], &fixture.vars)?;
    wait("keyboard probe", || {
        Ok((ui(fixture)?["probes"] == before + 1).then_some(()))
    })?;
    require(
        ui(fixture)?["layout"] == *layout,
        "Widget layout changed during recovery",
    )?;
    Ok(())
}
fn activate(fixture: &Fixture) -> Result<()> {
    ipc(fixture, "activate", &[])?;
    Ok(())
}
fn start_ui(fixture: &mut Fixture, name: &str) -> Result<usize> {
    let qml = path(&fixture.qml);
    fixture.start(name, "quickshell", &["-p", &qml], false)
}
fn available(fixture: &Fixture) -> Result<bool> {
    let state = ui(fixture)?;
    Ok(state["available"] == true && !state["rows"].as_array().is_some_and(Vec::is_empty))
}
fn unavailable(fixture: &Fixture) -> Result<bool> {
    let state = ui(fixture)?;
    Ok(state["available"] == false && state["rows"].as_array().is_some_and(Vec::is_empty))
}
pub fn run(fixture: &mut Fixture) -> Result<()> {
    prepare(fixture)?;
    let (first, first_log, ui_index) = initial(fixture)?;
    let saved_layout = layout(fixture)?;
    revoke(fixture, first, &first_log)?;
    let mut checks =
        vec!["Actual producer SIGKILL revokes actions without removing retained history"];
    watcher::check(fixture, &mut checks, ui_index, &saved_layout)?;
    service::check(fixture, &mut checks, &saved_layout)?;
    shell::check(fixture, &mut checks, ui_index, &saved_layout)?;
    logs(fixture)?;
    save(
        &fixture.options.output.join("result.json"),
        &json!({"passed":true,"checks":checks,"scope":"Private bus/compositor, synthetic producers and owned controls \
            only; native widget drag/mask acceptance is separate widget-catalogue-rust fixture"}),
    )?;
    Ok(())
}
mod initial;
mod service;
mod shell;
mod watcher;
use initial::*;
