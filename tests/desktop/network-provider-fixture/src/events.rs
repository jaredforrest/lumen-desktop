use super::*;

pub(super) fn receive(
    receiver: &mpsc::Receiver<std::result::Result<Value, String>>,
    events: &mut Vec<Value>,
    wanted: impl Fn(&Value) -> bool,
) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(format!("Network client timed out: {events:?}").into());
        }
        let event = receiver
            .recv_timeout(remaining)
            .map_err(|_| format!("Network client timed out or closed: {events:?}"))??;
        let found = wanted(&event);
        events.push(event.clone());
        if found {
            return Ok(event);
        }
    }
}
pub(super) fn send(
    child: &mut Child,
    receiver: &mpsc::Receiver<std::result::Result<Value, String>>,
    events: &mut Vec<Value>,
    request: Value,
) -> Result<Value> {
    let input = child.stdin.as_mut().ok_or("Network client stdin closed")?;
    writeln!(input, "{request}")?;
    input.flush()?;
    let id = request["id"].clone();
    receive(receiver, events, |event| event["id"] == id)
}
