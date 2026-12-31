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

mod discovery;
mod pipes;
mod provider;
mod selection;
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
fn immutable(path: &Path, executable: bool) -> Result<PathBuf> {
    let p = fs::canonicalize(path).map_err(|_| "Configured sharing provider is unavailable")?;
    if !p.starts_with("/nix/store")
        || !p.is_file()
        || (executable && p.metadata().map_err(|_| "Unavailable provider")?.mode() & 0o111 == 0)
    {
        return Err("An immutable configured share provider is required".into());
    }
    Ok(p)
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
struct Provider {
    id: String,
    label: String,
    executable: PathBuf,
    mode: String,
}
fn valid_id(s: &str) -> bool {
    s.len() <= 48
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn configured(manifest: Option<PathBuf>) -> Result<Vec<Provider>> {
    let Some(path) = manifest else {
        return Ok(vec![]);
    };
    let p = immutable(&path, false)?;
    let data = read_bounded(&p)?;
    let mut values: Vec<Provider> =
        serde_json::from_slice(&data).map_err(|_| "Invalid share provider configuration")?;
    if values.len() > 4 {
        return Err("At most four share providers are supported".into());
    }
    let mut ids = std::collections::HashSet::new();
    for v in &mut values {
        if !valid_id(&v.id)
            || !ids.insert(v.id.clone())
            || !valid_text(&v.label, 80)
            || !matches!(v.mode.as_str(), "protocol" | "nearby")
        {
            return Err("Invalid share provider configuration".into());
        }
        v.executable = immutable(&v.executable, true)?;
    }
    Ok(values)
}
fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let mut data = vec![];
    fs::File::open(path)
        .map_err(|_| "Cannot read sharing configuration")?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| "Cannot read sharing configuration")?;
    if data.len() > LIMIT {
        Err("Sharing configuration exceeds size limit".into())
    } else {
        Ok(data)
    }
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
            json!({"state":if live.state=="offline"{"offline"}else{"error"},"detail":"Destination unavailable. Open its application, then refresh destinations."}),
        );
    }
    if live.fingerprint != request.fingerprint {
        return Err("Destination changed. Refresh destinations and choose again.".into());
    }
    let paths = selection(&request.files)?;
    if p.mode == "nearby" {
        let mut command = vec![p.executable.to_string_lossy().into_owned(), "send".into()];
        for path in paths {
            command.push(path.to_str().ok_or("This destination cannot preserve this filename. Choose another destination or rename a copy.")?.into())
        }
        return Ok(
            json!({"state":"handoff","command":command,
                    "detail":"Complete sharing in the provider application. Delivery is unconfirmed."}),
        );
    }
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
    let o:Outcome=serde_json::from_slice(&raw).map_err(
        |_|"Provider returned invalid outcome. Delivery is unconfirmed; check its application before retrying.")?;
    if o.schema != 1
        || !matches!(
            o.state.as_str(),
            "completed" | "cancelled" | "offline" | "error" | "opened"
        )
        || !valid_text(&o.detail, 160)
    {
        return Err("Provider returned invalid outcome. Delivery is unconfirmed; check its application before retrying.".into());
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
    unsafe {
        libc::signal(libc::SIGTERM, interrupt as *const () as usize);
        libc::signal(libc::SIGINT, interrupt as *const () as usize);
    }
    let result = run().unwrap_or_else(|detail| json!({"state":"error","detail":detail}));
    println!("{}", result);
}
