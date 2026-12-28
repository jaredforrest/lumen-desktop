use super::*;
fn configure(ctx: &Context, peer: &Path, uris: &[String]) -> Result<()> {
    need(uris.len() == 2, "Expected two offered URIs")?;
    need(
        ipc(
            ctx,
            peer,
            "offerPeer",
            "configureUris",
            &[&uris[0], &uris[1]],
        )? == "true",
        "Peer URI configuration refused",
    )?;
    wait("peer URI MIME bytes", || {
        let row = state(ctx, peer, "offerPeer")?;
        Ok((row["uris"] == json!(uris)
            && row["mimeBytes"] == uris.iter().map(|u| u.len() + 2).sum::<usize>())
        .then_some(()))
    })?;
    Ok(())
}
fn position(ctx: &Context, peer: &Path, id: &Value) -> Result<(f64, f64)> {
    ctx.checked(&format!("[con_id={id}] focus"))?;
    let node = wait("focused peer", || {
        Ok(ctx.find(id)?.filter(|row| row["focused"] == true))
    })?;
    let peer_state = state(ctx, peer, "offerPeer")?;
    need(
        node["window_rect"]["width"] == peer_state["width"]
            && node["window_rect"]["height"] == peer_state["height"],
        "Peer surface dimensions changed",
    )?;
    let x = node["rect"]["x"].as_f64().ok_or("Peer x missing")?
        + node["window_rect"]["x"]
            .as_f64()
            .ok_or("Peer window x missing")?
        + peer_state["x"].as_f64().ok_or("Peer target x missing")?;
    let y = node["rect"]["y"].as_f64().ok_or("Peer y missing")?
        + node["window_rect"]["y"]
            .as_f64()
            .ok_or("Peer window y missing")?
        + peer_state["y"].as_f64().ok_or("Peer target y missing")?;
    Ok((x, y))
}
fn drag(ctx: &mut Context, peer: &Path, (x, y): (f64, f64)) -> Result<()> {
    ctx.move_pointer((x, y))?;
    wait("peer hover", || {
        Ok((state(ctx, peer, "offerPeer")?["hovered"] == true).then_some(()))
    })?;
    ctx.press()?;
    wait("peer press", || {
        Ok((state(ctx, peer, "offerPeer")?["pressed"] == true).then_some(()))
    })?;
    ctx.move_pointer((x + 16.0, y))?;
    ctx.move_pointer((x + 32.0, y))?;
    wait("native drag active", || {
        Ok((state(ctx, peer, "offerPeer")?["active"] == true).then_some(()))
    })?;
    Ok(())
}
fn wait_for_drop(ctx: &Context, dock: &Path, key: &str, accepted: bool) -> Result<()> {
    if accepted {
        wait("Dock contains native offer", || {
            let row = state(ctx, dock, "dockOffer")?;
            Ok(row["drops"]
                .as_array()
                .is_some_and(|items| {
                    items
                        .iter()
                        .any(|item| item["key"] == key && item["contains"] == true)
                })
                .then_some(()))
        })?;
    } else {
        wait("active refused compositor drag", || {
            let seats = ctx.sway(&["-t", "get_seats"])?;
            Ok(seats
                .as_array()
                .is_some_and(|rows| rows.iter().any(|seat| seat["lumen_drag"]["active"] == true))
                .then_some(()))
        })?;
    }
    Ok(())
}
pub(super) fn start_offer(
    ctx: &mut Context,
    peer: &Path,
    dock: &Path,
    id: &Value,
    uris: &[String],
    key: &str,
    accepted: bool,
) -> Result<()> {
    configure(ctx, peer, uris)?;
    let point = position(ctx, peer, id)?;
    drag(ctx, peer, point)?;
    ctx.move_pointer(target(ctx, dock, key)?)?;
    wait_for_drop(ctx, dock, key, accepted)
}
