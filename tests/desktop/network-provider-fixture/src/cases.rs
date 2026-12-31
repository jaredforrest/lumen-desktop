use super::*;

pub(super) fn reject_credentials(
    uri: &str,
    child: &mut Child,
    receiver: &mpsc::Receiver<std::result::Result<Value, String>>,
    events: &mut Vec<Value>,
) -> Result<()> {
    let ready = receive(receiver, events, |event| event["event"] == "ready")?;
    if !ready["protocols"]
        .as_array()
        .is_some_and(|protocols| protocols.iter().any(|item| item == "dav"))
    {
        return Err(format!("Network client did not advertise DAV: {ready}").into());
    }
    let secret_uri = format!("{uri}?token=hidden-secret");
    let rejected = send(
        child,
        receiver,
        events,
        json!({"id":10,"action":"connect","uri":secret_uri}),
    )?;
    if !rejected["error"]
        .as_str()
        .is_some_and(|error| !error.is_empty())
        || events
            .iter()
            .any(|event| event.to_string().contains("hidden-secret"))
    {
        return Err(format!("Credential URI was accepted or leaked: {rejected}").into());
    }
    let rejected = send(
        child,
        receiver,
        events,
        json!({"id":11,"action":"connect","uri":uri,"password":"hidden-secret"}),
    )?;
    if !rejected["error"]
        .as_str()
        .is_some_and(|error| !error.is_empty())
        || events
            .iter()
            .any(|event| event.to_string().contains("hidden-secret"))
    {
        return Err(format!("Credential field was accepted or leaked: {rejected}").into());
    }
    Ok(())
}

pub(super) fn browse(
    uri: &str,
    child: &mut Child,
    receiver: &mpsc::Receiver<std::result::Result<Value, String>>,
    events: &mut Vec<Value>,
) -> Result<(Value, usize)> {
    let connected = send(
        child,
        receiver,
        events,
        json!({"id":1,"action":"connect","uri":uri}),
    )?;
    if connected["connected"] != true {
        return Err(format!("DAV connect failed: {connected}").into());
    }
    let connection = connected["connectionId"].clone();
    let browsed = send(
        child,
        receiver,
        events,
        json!({"id":2,"action":"browse","connectionId":connection}),
    )?;
    let rows = browsed["rows"]
        .as_array()
        .ok_or("DAV browse did not return rows")?;
    if !browsed["error"].is_null()
        || rows.len() != 100
        || browsed["limited"] != true
        || !rows.iter().all(|row| {
            row["name"]
                .as_str()
                .is_some_and(|name| name.starts_with("fixture-"))
        })
    {
        return Err(format!("DAV browse was not bounded: {browsed}").into());
    }
    let row_count = rows.len();
    Ok((connection, row_count))
}

pub(super) fn reject_outside(
    child: &mut Child,
    receiver: &mpsc::Receiver<std::result::Result<Value, String>>,
    events: &mut Vec<Value>,
    connection: &Value,
) -> Result<()> {
    let outside = send(
        child,
        receiver,
        events,
        json!({"id":12,"action":"browse","connectionId":connection,"uri":"dav://127.0.0.1:1/outside"}),
    )?;
    if !outside["error"]
        .as_str()
        .is_some_and(|error| !error.is_empty())
        || outside.get("rows").is_some()
    {
        return Err(format!("Out-of-scope browse was accepted: {outside}").into());
    }
    Ok(())
}

pub(super) fn cancel(
    uri: &str,
    child: &mut Child,
    receiver: &mpsc::Receiver<std::result::Result<Value, String>>,
    events: &mut Vec<Value>,
    connection: &Value,
) -> Result<()> {
    let input = child.stdin.as_mut().ok_or("Network client stdin closed")?;
    writeln!(
        input,
        "{}",
        json!({"id":4,"action":"browse","connectionId":connection,"uri":format!("{uri}slow")})
    )?;
    writeln!(input, "{}", json!({"id":5,"action":"cancel","target":4}))?;
    input.flush()?;
    let cancelled = receive(receiver, events, |event| event["id"] == 4)?;
    if cancelled["cancelled"] != true || cancelled.get("rows").is_some() {
        return Err(format!("Cancelled browse produced rows: {cancelled}").into());
    }
    let acknowledged = receive(receiver, events, |event| event["id"] == 5)?;
    if acknowledged["cancelled"] != 4 {
        return Err(format!("Cancellation was not acknowledged: {acknowledged}").into());
    }
    Ok(())
}

pub(super) fn disconnect(
    child: &mut Child,
    receiver: &mpsc::Receiver<std::result::Result<Value, String>>,
    events: &mut Vec<Value>,
    connection: &Value,
    row_count: usize,
) -> Result<()> {
    thread::sleep(Duration::from_millis(1200));
    let disconnected = send(
        child,
        receiver,
        events,
        json!({"id":3,"action":"disconnect","connectionId":connection}),
    )?;
    if disconnected["disconnected"] != true
        || events.iter().filter(|event| event["id"] == 4).count() != 1
    {
        return Err(format!("DAV disconnect or late cancellation failed: {disconnected}").into());
    }
    println!(
        "{}",
        json!({"realDavConnectBrowseDisconnect":true,"credentialCollection":"none; anonymous loopback fixture",
                "rows":row_count})
    );
    Ok(())
}
