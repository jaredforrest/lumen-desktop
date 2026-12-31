use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_OBJECTS: usize = 16_384;
const MAX_ROWS: usize = 64;
const DEADLINE: f64 = 2.0;
const COVERAGE: &str =
    "PipeWire-visible graph only. Direct device access, hidden nodes and other capture paths are not assessed.";
const UNAVAILABLE: &str =
    "Capture observations are unavailable; no idle or permission conclusion can be drawn.";

fn unavailable(reason: &str) -> Value {
    json!({"available":false,"rows":[],"coverage":COVERAGE,"error":reason})
}

mod dump;
mod graph;
use dump::read_graph;
use graph::describe;
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "snapshot".into());
    let result = match mode.as_str() {
        "snapshot" => Ok(read_graph()
            .and_then(|graph| describe(&graph))
            .unwrap_or_else(|_| unavailable(UNAVAILABLE))),
        "graph" => read_graph(),
        "describe" => (|| -> Result<Value, String> {
            let mut input = Vec::new();
            std::io::stdin()
                .take((MAX_BYTES + 1) as u64)
                .read_to_end(&mut input)
                .map_err(|error| error.to_string())?;
            if input.len() > MAX_BYTES {
                Err("Capture graph exceeds supported byte limit".into())
            } else {
                serde_json::from_slice::<Value>(&input)
                    .map_err(|error| error.to_string())
                    .and_then(|value| describe(&value))
            }
        })(),
        _ => Err("Unknown capture observation command".into()),
    };
    match result {
        Ok(value) => println!("{value}"),
        Err(_) if mode == "snapshot" => println!("{}", unavailable(UNAVAILABLE)),
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            std::process::exit(1);
        }
    }
}
