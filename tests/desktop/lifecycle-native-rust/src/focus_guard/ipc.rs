use super::*;

pub(super) fn rpc(f: &Fixture, kind: u32, payload: &str) -> Result<Value> {
    let mut socket = UnixStream::connect(f.vars.get("SWAYSOCK").ok_or("Private socket missing")?)?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut packet = b"i3-ipc".to_vec();
    packet.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    packet.extend_from_slice(&kind.to_le_bytes());
    packet.extend_from_slice(payload.as_bytes());
    socket.write_all(&packet)?;
    let mut header = [0; 14];
    socket.read_exact(&mut header)?;
    require(
        &header[..6] == b"i3-ipc" && u32::from_le_bytes(header[10..14].try_into()?) == kind,
        "Private IPC response mismatch",
    )?;
    let len = u32::from_le_bytes(header[6..10].try_into()?) as usize;
    require(len <= 4 * 1024 * 1024, "Fixture reply exceeds bound")?;
    let mut bytes = vec![0; len];
    socket.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
pub(super) fn flat(tree: &Value) -> Vec<Value> {
    let mut all = Vec::new();
    Fixture::nodes(tree, &mut all);
    all
}
pub(super) fn node(f: &Fixture, title: &str) -> Result<Value> {
    wait("owned client native surface", || {
        Ok(flat(&f.tree()?).into_iter().find(|n| {
            n["name"] == title
                && n["shell"] == "xdg_shell"
                && n["foreign_toplevel_identifier"].is_string()
        }))
    })
}
pub(super) fn focused(tree: &Value) -> Result<Value> {
    flat(tree)
        .into_iter()
        .find(|n| n["focused"] == true && n["shell"] == "xdg_shell")
        .ok_or_else(|| "No native focus".into())
}
pub(super) fn yes(f: &Fixture, command: &str) -> Result<()> {
    let reply = rpc(f, 0, command)?;
    require(
        reply
            .as_array()
            .is_some_and(|r| !r.is_empty() && r.iter().all(|r| r["success"] == true)),
        format!("Setup command rejected: {command}: {reply}"),
    )
}
pub(super) fn focus(f: &Fixture, id: &Value) -> Result<()> {
    yes(f, &format!("[con_id={id}] focus"))?;
    wait_true("actual captured native focus", || {
        Ok(focused(&f.tree()?)?["id"] == *id)
    })
}
pub(super) fn captured(f: &Fixture, id: &Value, unhide: &[i64], space: bool) -> Result<Vec<u8>> {
    let tree = f.tree()?;
    let source = focused(&tree)?;
    let source = json!({"kind":"native","conId":source["id"],"foreignId":source["foreign_toplevel_identifier"]});
    let plan = native_focus_plan(&tree, id.as_i64().ok_or("Container ID")?, unhide, space)?;
    Ok(guard::packet(&tree, &source, &plan.target, &plan.actions)?)
}
pub(super) fn dispatch(f: &Fixture, packet: &[u8], success: bool, label: &str) -> Result<()> {
    let before = f.tree()?;
    let command = guard::command(packet)?;
    let reply = rpc(f, 0, &command)?;
    let after = f.tree()?;
    save(
        &f.options.output.join(format!("guard-{label}.json")),
        &json!({"packetHex":command.strip_prefix("lumen_focus_guard "),"before":before,"reply":reply,"after":after}),
    )?;
    require(
        reply
            .as_array()
            .is_some_and(|r| r.len() == 1 && r[0]["success"] == success),
        format!("Guard result differs: {label}: {reply}"),
    )?;
    if !success {
        require(
            reply[0]["error"]
                .as_str()
                .is_some_and(|e| e.starts_with("LFG_REJECTED:")),
            "Rejection was not preflight-only",
        )?;
        require(
            focused(&before).ok().map(|n| n["id"].clone())
                == focused(&after).ok().map(|n| n["id"].clone()),
            "Rejected guard changed source focus",
        )?;
    }
    Ok(())
}
pub(super) fn client_command(f: &mut Fixture, index: usize, text: &str) -> Result<()> {
    let log = f.options.output.join("relationships.log");
    let before = fs::read_to_string(&log)?.len();
    f.processes[index]
        .0
        .stdin
        .as_mut()
        .ok_or("Client stdin missing")?
        .write_all(format!("{text}\n").as_bytes())?;
    wait_true("client protocol acknowledgement", || {
        Ok(fs::read_to_string(&log)?
            .get(before..)
            .is_some_and(|s| s.contains(&format!("ack {text}\n"))))
    })
}
pub(super) fn witness_len(packet: &[u8], offset: usize) -> usize {
    16 + u32::from_be_bytes(packet[offset + 12..offset + 16].try_into().unwrap()) as usize
}
pub(super) fn action_offsets(packet: &[u8]) -> Vec<usize> {
    let mut offset = 5;
    if packet[4] == 1 {
        offset += witness_len(packet, offset);
    }
    offset += witness_len(packet, offset);
    offset += 32;
    let count = u32::from_be_bytes(packet[offset..offset + 4].try_into().unwrap()) as usize;
    offset += 4;
    let mut result = Vec::new();
    for _ in 0..count {
        result.push(offset);
        offset += 1 + witness_len(packet, offset + 1);
    }
    result
}
