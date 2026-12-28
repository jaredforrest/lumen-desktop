use lumen_file_jobs::trash::Trash;
use lumen_file_jobs::{JobResult, Jobs, default_journal, trash_items};
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

mod client;
mod server;
use client::{client, trash_client};
use server::serve;
fn endpoint() -> JobResult<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is missing")?)
            .join("lumen-file-operations.sock"),
    )
}

fn read_line(stream: &mut impl Read, max: usize) -> JobResult<Vec<u8>> {
    let mut line = Vec::new();
    let mut byte = [0_u8];
    while line.len() < max {
        let count = stream.read(&mut byte).map_err(|error| error.to_string())?;
        if count == 0 || byte[0] == b'\n' {
            return Ok(line);
        }
        line.push(byte[0]);
    }
    Err("File operation request is too large".into())
}

fn main() {
    let mode = env::args().nth(1).unwrap_or_else(|| "request".into());
    let result = match mode.as_str() {
        "serve" => serve().map(|_| None),
        "request" => client().map(Some),
        "trash-client" => trash_client().map(|_| None),
        "trash-items" => trash_items().map(|items| Some(json!(items))),
        _ => Err("Unknown file job command".into()),
    };
    match result {
        Ok(Some(value)) => println!("{value}"),
        Ok(None) => (),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
