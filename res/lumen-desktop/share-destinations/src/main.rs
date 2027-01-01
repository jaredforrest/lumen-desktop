use serde::{Deserialize, Serialize};
use serde_json::{Value, json, value::RawValue};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::unix::{ffi::OsStringExt, fs::MetadataExt, io::AsRawFd, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

mod configuration;
mod discovery;
mod pipes;
mod provider;
mod selection;
use configuration::configured;
use discovery::{describe, listing};
use provider::exchange;
use selection::selection;
type Result<T> = std::result::Result<T, String>;
const LIMIT: usize = 65536;
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
extern "C" fn interrupt(_: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}
fn valid_text(s: &str, max: usize) -> bool {
    !s.is_empty() && s.chars().count() <= max && !s.chars().any(|c| (c as u32) < 32)
}
fn hash(s: &[u8]) -> String {
    hex::encode(Sha256::digest(s))
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
struct Provider {
    id: String,
    label: String,
    executable: PathBuf,
    mode: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct File {
    path: Box<RawValue>,
    device: String,
    inode: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: String,
    fingerprint: String,
    files: Vec<File>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Outcome {
    schema: u8,
    state: String,
    detail: String,
}
fn invoke(providers: &[Provider], request: &Request) -> Result<Value> {
    let p = providers
        .iter()
        .find(|p| p.id == request.id)
        .ok_or("Destination changed. Refresh destinations and choose again.")?;
    let live = describe(p)?;
    if live.state != "ready" {
        return Ok(
            json!({
                "state": if live.state == "offline" { "offline" } else { "error" },
                "detail": "Destination unavailable. Open its application, then refresh destinations."
            }),
        );
    }
    if live.fingerprint != request.fingerprint {
        return Err("Destination changed. Refresh destinations and choose again.".into());
    }
    let paths = selection(&request.files)?;
    if p.mode == "nearby" {
        let mut command = vec![p.executable.to_string_lossy().into_owned(), "send".into()];
        for path in paths {
            let filename = path.to_str().ok_or(
                "This destination cannot preserve this filename. Choose another destination or rename a copy.",
            )?;
            command.push(filename.into());
        }
        return Ok(
            json!({"state":"handoff","command":command,
                    "detail":"Complete sharing in the provider application. Delivery is unconfirmed."}),
        );
    }
    share_files(p, request)
}

fn share_files(p: &Provider, request: &Request) -> Result<Value> {
    const INVALID_OUTCOME: &str = "Provider returned invalid outcome. Delivery is unconfirmed; \
        check its application before retrying.";
    #[derive(Serialize)]
    struct Payload<'a> {
        schema: u8,
        files: &'a [File],
    }
    let data = serde_json::to_vec(&Payload {
        schema: 1,
        files: &request.files,
    })
    .map_err(|_| "Invalid sharing request")?;
    let raw = exchange(
        &p.executable,
        "share-files",
        Some(&data),
        Duration::from_secs(120),
    )
    .map_err(|_| "Provider outcome is unconfirmed. Check its application before trying again.")?;
    let o: Outcome = serde_json::from_slice(&raw).map_err(|_| INVALID_OUTCOME)?;
    if o.schema != 1
        || !matches!(
            o.state.as_str(),
            "completed" | "cancelled" | "offline" | "error" | "opened"
        )
        || !valid_text(&o.detail, 160)
    {
        return Err(INVALID_OUTCOME.into());
    }
    Ok(json!({"state":o.state,"detail":o.detail}))
}
fn run() -> Result<Value> {
    let providers = configured(
        std::env::var_os("LUMEN_SHARE_DESTINATIONS")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
    )?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [a] if a == "list" => {
            let result = listing(&providers);
            if INTERRUPTED.load(Ordering::SeqCst) {
                Err("Sharing interrupted; provider outcome is unconfirmed".into())
            } else {
                Ok(result)
            }
        }
        [a, data] if a == "invoke" && data.len() <= LIMIT => invoke(
            &providers,
            &serde_json::from_str(data).map_err(|_| "Invalid sharing request")?,
        ),
        _ => Err("Expected list or one bounded explicit sharing request".into()),
    }
}
fn main() {
    // SAFETY: The C handler has static lifetime and only stores to a lock-free atomic flag.
    unsafe {
        libc::signal(libc::SIGTERM, interrupt as *const () as usize);
        libc::signal(libc::SIGINT, interrupt as *const () as usize);
    }
    let result = run().unwrap_or_else(|detail| json!({"state":"error","detail":detail}));
    println!("{}", result);
}
