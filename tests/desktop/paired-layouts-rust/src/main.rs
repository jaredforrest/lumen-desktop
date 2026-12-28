//! Native paired full-output identity, divider, and restore lifecycle acceptance.
mod documented_negatives;
mod scratchpad_preflight;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(fail(message)) }
}
fn unavailable_reply(status: Option<i32>, stdout: &[u8], expected_error: &str) -> Result<Value> {
    let answer: Value = serde_json::from_slice(stdout)?;
    require(
        status == Some(2)
            && answer.as_array().is_some_and(|rows| rows.len() == 1)
            && answer[0]["success"] == false
            && answer[0]["parse_error"] == true
            && answer[0]["error"] == expected_error,
        format!("Expected exact unavailable action reply, got {status:?}: {answer}"),
    )?;
    Ok(answer)
}
fn i(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_i64()
        .ok_or_else(|| fail(format!("Missing integer {key}: {value}")))
}
fn f(value: &Value, key: &str) -> Result<f64> {
    value[key]
        .as_f64()
        .ok_or_else(|| fail(format!("Missing number {key}: {value}")))
}
fn id(value: &Value) -> Result<i64> {
    i(value, "id")
}
struct Options {
    sway: PathBuf,
    pointer: PathBuf,
    keyboard: PathBuf,
    constraint: PathBuf,
    state: PathBuf,
    output: PathBuf,
    private: Option<PathBuf>,
    effects: bool,
    divider_only: bool,
    scratchpad_only: bool,
}
use arguments::options;
fn program(name: &str, values: &BTreeMap<String, String>) -> Result<PathBuf> {
    let path = values.get("PATH").ok_or("Pinned PATH missing")?;
    for folder in env::split_paths(path) {
        let candidate = folder.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(fail(format!("{name} unavailable in pinned PATH")))
}
use sandbox::outer;
struct Children(Vec<Child>);
fn wait<T>(label: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut last_error = None;
    loop {
        match probe() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => {}
            Err(error) => last_error = Some(error.to_string()),
        }
        if Instant::now() >= deadline {
            return Err(fail(format!(
                "Paired layouts timed out waiting for {label}: {}",
                last_error.unwrap_or_default()
            )));
        }
        thread::sleep(Duration::from_millis(40));
    }
}
use tree::{call, find_node, first_file, workspace_node};
struct Fixture<'a> {
    options: &'a Options,
    values: BTreeMap<String, String>,
    swaymsg: PathBuf,
    foot: PathBuf,
    grim: PathBuf,
    children: Children,
    pointer: usize,
}
fn run(options: &Options) -> Result<()> {
    let fixture = &mut Fixture::new(options)?;
    let x = &options.output;
    let (aa, bb, cc) = pair::launch(fixture)?;
    let ids = [aa, bb, cc];
    let mut original = BTreeMap::new();
    let mut original_ws = BTreeMap::new();
    pair::remember(fixture, ids, &mut original, &mut original_ws)?;
    scratchpad_preflight::run(fixture, aa, bb)?;
    if options.scratchpad_only {
        return Ok(());
    }
    scenarios::creation(fixture, x, aa, bb, &original_ws)?;
    let (elapsed, after_repress, after_second_drag) = scenarios::divider(options, fixture, aa, cc)?;
    if options.divider_only {
        divider::report(fixture, x, aa, after_repress, elapsed, after_second_drag)?;
        return Ok(());
    }
    scenarios::placement(fixture, aa, bb, cc, &original, &original_ws)?;
    scenarios::bounds(fixture, aa)?;
    scenarios::transient(fixture, aa, cc)?;
    scenarios::survivors(fixture, aa)?;
    scenarios::output_loss(fixture, x, aa, cc)?;
    output::report(options, x, &ids, &original)
}
fn main() {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.private.is_some() {
            run(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(error) = result {
        eprintln!("Paired layouts fixture failed: {error}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_action_requires_exact_native_failure() {
        let body =
            br#"[{"success":false,"parse_error":true,"error":"Window action is unavailable"}]"#;
        let expected = "Window action is unavailable";
        assert!(unavailable_reply(Some(2), body, expected).is_ok());
        assert!(unavailable_reply(Some(0), body, expected).is_err());
        assert!(unavailable_reply(None, body, expected).is_err());
        assert!(unavailable_reply(Some(2), b"[]", expected).is_err());
        assert!(
            unavailable_reply(
                Some(2),
                br#"[{"success":false,"parse_error":true,"error":"Unknown command"}]"#,
                expected
            )
            .is_err()
        );
    }
}
mod arguments;
mod bounds;
mod children;
mod client;
mod commands;
mod detach;
mod divider;
mod output;
mod pair;
mod placement;
mod sandbox;
mod scenarios;
mod startup;
mod transient;
mod tree;
