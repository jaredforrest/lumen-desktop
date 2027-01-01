use super::{
    AsRawFd, Duration, HashSet, PathBuf, Policy, Result, UnixStream, Value, Write, epoch,
    json, membership_command, place, receive, refresh, send, socket, sway,
};
pub(super) fn run_watch(mut policy: Policy) -> Result<()> {
    let path = socket()?;
    let expected = epoch(&path)?;
    let mut events = UnixStream::connect(&path).map_err(|e| e.to_string())?;
    events
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    send(
        &mut events,
        2,
        "[\"window\",\"workspace\",\"output\",\"tick\"]",
    )?;
    let (kind, ack) = receive(&mut events)?;
    if kind != 2 || ack["success"] != true {
        return Err("Compositor subscription failed".into());
    }
    refresh(&mut policy)?;
    let tree = sway(&["-t", "get_tree"])?;
    lumen_spaces::reconcile_membership_observed(
        &mut policy,
        &tree,
        &expected,
        &sway(&["-t", "get_version"])?,
        membership_command,
    )?;
    println!("{}", json!({"ready":true}));
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    events.set_read_timeout(None).map_err(|e| e.to_string())?;
    policy.release();
    listen(events, policy, path, expected)
}
fn listen(
    mut events: UnixStream,
    mut policy: Policy,
    path: PathBuf,
    expected: String,
) -> Result<()> {
    let mut pending = HashSet::<u64>::new();
    loop {
        let mut descriptor = libc::pollfd {
            fd: events.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: the event stream stays open and poll receives one writable descriptor.
        let status = unsafe { libc::poll(&mut descriptor, 1, 1000) };
        if status < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err("Compositor observation failed".into());
        }
        if epoch(&path)? != expected {
            return Err("Compositor session changed".into());
        }
        let ready = status > 0;
        let event = if ready {
            receive(&mut events)?.1
        } else {
            Value::Null
        };
        policy.begin()?;
        // Refresh also observes settings changes and renews captured display registrations.
        refresh(&mut policy)?;
        apply(&mut policy, &event, &mut pending)?;
        let tree = sway(&["-t", "get_tree"])?;
        lumen_spaces::reconcile_membership_observed(
            &mut policy,
            &tree,
            &expected,
            &sway(&["-t", "get_version"])?,
            membership_command,
        )?;
        policy.release();
    }
}
fn apply(policy: &mut Policy, event: &Value, pending: &mut HashSet<u64>) -> Result<()> {
    if event["change"] == "focus" && event["current"]["type"] == "workspace" {
        if let Some(id) = event["current"]["id"].as_i64() {
            policy.focus(id)?;
        }
    }
    let node = &event["container"];
    if event["change"] == "new" {
        if let Some(id) = node["id"].as_u64() {
            pending.insert(id);
        }
    }
    if node["id"].as_u64().is_some_and(|id| pending.contains(&id))
        && Policy::application(node).is_some()
    {
        let result = place(&policy, node)?;
        println!("{result}");
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        if let Some(id) = node["id"].as_u64() {
            pending.remove(&id);
        }
    }
    if event["change"] == "close" {
        if let Some(id) = node["id"].as_u64() {
            pending.remove(&id);
        }
    }
    Ok(())
}
