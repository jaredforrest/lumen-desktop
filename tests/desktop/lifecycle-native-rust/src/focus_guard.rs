//! Actual capture-to-dispatch races against the typed compositor command.
use crate::harness::{Fixture, Options, Result, require, save, wait, wait_true};
use ipc::{
    action_offsets, captured, client_command, dispatch, flat, focus, focused, node, rpc,
    witness_len, yes,
};
use lumen_window_policy::{guard, native_focus_plan};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};
fn unsupported(mut f: Fixture) -> Result<()> {
    require(
        rpc(&f, 7, "")?["native_focus_guard"] != 2,
        "Missing-capability fixture unexpectedly supports guard",
    )?;
    let observer = f.launch_input(Path::new("lumen-application-lifecycle"), "observer.log")?;
    wait_true("observer explicitly reports unsupported guard", || {
        let v = latest(&f)?;
        Ok(v["available"] == true
            && v["nativeGuardAvailable"] == false
            && v["nativeWindows"] == json!([]))
    })?;
    let (before, result) = request_unsupported(&mut f, observer)?;
    require(
        result["result"]["nativeFocus"]["requestId"] == "unsupported-1"
            && result["result"]["nativeFocus"]["requested"] == false,
        "Unsupported result lost owner",
    )?;
    require(
        focused(&f.tree()?)?["id"] == before,
        "Unsupported guard changed focus",
    )?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":["missing capability hides exact native captures",
                    "explicit correlated unsupported result without dispatch","native focus preserved"],
                "state":result}),
    )
}
pub fn run(options: Options) -> Result<()> {
    let mut f = Fixture::new(options)?;
    let (client, a, b, modal, other) = source::prepare(&mut f)?;
    if f.options.scenario == "focus-guard-unsupported" {
        return unsupported(f);
    }
    exercise_source(&mut f, &a, &other)?;
    let replacement = exercise_races(&mut f, &other, (&a, &b), &modal, client)?;
    exercise_packets(&mut f, &a, &replacement, &other)?;
    save(
        &f.options.output.join("result.json"),
        &json!({"passed":true,"checks":["version2 digest guard advertised","affirmative empty workspace source \
            positive","owned exclusive layer rejects false-none source","just-over-limit wire token rejected before \
            mutation","workspace topology change rejects stale packet","actual old unguarded source race \
            retained","new native focus rejects stale packet","new protocol modal rejects stale packet","captured \
            close and same-process replacement reject","truncated/trailing/unknownversion/source/operation reject \
            before mutation","duplicate final unhide rejected without partial group mutation","typed exact focus \
            positive","shared protocol modal redirect positive","captured group unhide positive","minimized \
            restoration positive","space restriction and permitted switching positive"],"scope":"Real compositor IPC \
            and native same-process parent/dialog surfaces; no host activation or kernel process-lifetime \
            atomicity claim"}),
    )
}

fn latest(f: &Fixture) -> Result<Value> {
    let text = fs::read_to_string(f.options.output.join("observer.log"))?;
    text.lines()
        .rev()
        .find_map(|line| serde_json::from_str::<Value>(line).ok())
        .ok_or_else(|| "No observer output".into())
}

fn request_unsupported(f: &mut Fixture, observer: usize) -> Result<(Value, Value)> {
    let before = focused(&f.tree()?)?["id"].clone();
    f.processes[observer]
        .0
        .stdin
        .as_mut()
        .ok_or("Observer stdin")?
        .write_all(b"{\"action\":\"focus_native\",\"requestId\":\"unsupported-1\"}\n")?;
    let result = wait("correlated explicit unsupported result", || {
        let text = fs::read_to_string(f.options.output.join("observer.log"))?;
        Ok(text
            .lines()
            .rev()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|value| {
                value["result"]["nativeFocus"]["requestId"] == "unsupported-1"
                    && value["result"]["nativeFocus"]["unsupported"] == true
            }))
    })?;
    Ok((before, result))
}

fn exercise_source(f: &mut Fixture, a: &Value, other: &Value) -> Result<()> {
    source::empty_workspace(f, a)?;

    let (layer_path, layer) = source::capture_layer(f, other)?;

    source::reject_false_none(f, a, &layer_path, layer)?;

    source::focus_target(f, other, a)?;

    Ok(())
}

fn exercise_races(
    f: &mut Fixture,
    other: &Value,
    (a, b): (&Value, &Value),
    modal: &Value,
    client: usize,
) -> Result<Value> {
    races::unguarded(f, other, a, b)?;

    races::change_source(f, other, a, b)?;

    races::modal_redirect(f, other, a, modal, client)?;

    let replacement = races::replace_target(f, other, b, client)?;

    Ok(replacement)
}

fn exercise_packets(f: &mut Fixture, a: &Value, replacement: &Value, other: &Value) -> Result<()> {
    packets::malformed(f, a)?;

    packets::bad_tokens(f)?;

    packets::workspace_change(f, a, other)?;

    let group = packets::prepare_group(f, a, replacement, other)?;

    let valid = packets::reject_duplicate(f, a, group)?;

    packets::accept_group(f, valid)?;

    packets::minimize(f, a, other)?;

    packets::switch_spaces(f, a, other)?;

    Ok(())
}
mod ipc;
mod packets;
mod races;
mod source;
