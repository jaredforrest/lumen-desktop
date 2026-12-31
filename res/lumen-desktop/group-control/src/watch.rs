use super::{
    Duration, Native, Result, UnixStream, Value, flag, json, receive, send, socket,
};
pub(super) fn watch_groups() -> Result<()> {
    let empty = json!({"available":false,"enabled":false,"locked":true,"outputs":[]});
    println!("{empty}");
    let result = (|| -> Result<()> {
        let mut native = Native::open()?;
        let mut events = socket(&native.path, Duration::from_millis(600))?;
        send(
            &mut events,
            2,
            "[\"window\",\"workspace\",\"output\",\"tick\",\"shutdown\"]",
        )?;
        if !flag(&receive(&mut events)?.1["success"]) {
            return Err("Compositor event subscription failed".into());
        }
        loop {
            let value = native.group_snapshot()?;
            println!("{value}");
            match receive(&mut events) {
                Ok((0x8000_0006, _)) => return Ok(()),
                Ok(_) => (),
                Err(error)
                    if error.contains("timed out")
                        || error.contains("temporarily unavailable")
                        || error.contains("Resource temporarily unavailable") =>
                {
                    ()
                }
                Err(error) => return Err(error),
            }
        }
    })();
    println!("{empty}");
    result
}

pub(super) fn drag_state(seats: &Value, seat: &str, serial: &mut i64, active: &mut bool) -> bool {
    let Some(found) = seats
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["name"] == seat))
    else {
        return false;
    };
    let value = &found["lumen_drag"];
    if value["version"].as_u64() != Some(1) || !value["active"].is_boolean() {
        return false;
    }
    let Some(next) = value["serial"].as_i64().filter(|next| *next >= 0) else {
        return false;
    };
    if next > *serial {
        *serial = next;
        *active = flag(&value["active"]);
    }
    true
}
pub(super) fn watch_drag() -> Result<()> {
    let seat = std::env::var("LUMEN_DESKTOP_SEAT").unwrap_or_else(|_| "seat0".into());
    println!("{}", json!({"active":false,"available":false}));
    let result = observe_drag(&seat);
    println!("{}", json!({"active":false,"available":false}));
    result
}

fn observe_drag(seat: &str) -> Result<()> {
    let mut native = Native::open()?;
    let mut events = socket(&native.path, Duration::from_secs(5))?;
    send(&mut events, 2, "[\"tick\"]")?;
    if !flag(&receive(&mut events)?.1["success"]) {
        return Err("Compositor event subscription failed".into());
    }
    if !flag(&native.query(7, "")?["native_file_drag_state"]) {
        return Err("Native drag facts unavailable".into());
    }
    drag_events(&mut native, events, seat)
}
fn drag_events(native: &mut Native, mut events: UnixStream, seat: &str) -> Result<()> {
    let mut serial = -1;
    let mut active = false;
    if !drag_state(&native.query(101, "")?, seat, &mut serial, &mut active) {
        return Err("Native drag facts unavailable".into());
    }
    println!("{}", json!({"active":active,"available":true}));
    events
        .set_read_timeout(None)
        .map_err(|error| error.to_string())?;
    loop {
        let (kind, event) = receive(&mut events)?;
        if kind != 0x8000_0007 {
            continue;
        }
        let Some(payload) = event["payload"]
            .as_str()
            .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        else {
            continue;
        };
        if payload["kind"] != "lumen-drag" {
            continue;
        }
        if !drag_state(&native.query(101, "")?, seat, &mut serial, &mut active) {
            return Err("Native drag facts unavailable".into());
        }
        println!("{}", json!({"active":active,"available":true}));
    }
}
