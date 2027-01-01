//! Installed durable history lifecycle in an owned disposable stdio boundary.
use lumen_office_workflows::{Result, ensure, error};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{OpenOptionsExt, PermissionsExt},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use wait_timeout::ChildExt;

const META: usize = 8 * 1024 * 1024;
const ORIGINAL: &str = "Disposable complete original document";
const PASSWORD: &str = "Synthetic history acceptance password";
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn digest(path: &Path) -> Result<String> {
    Ok(hash(&fs::read(path)?))
}
struct Options {
    writer: PathBuf,
    output: PathBuf,
    inside: bool,
    capacity: bool,
}
struct Provider {
    tool: &'static str,
    child: Child,
    serial: u64,
    index: usize,
    facts: Vec<Value>,
    closed: bool,
    trace: PathBuf,
    timeout: Duration,
}
#[path = "word_history/archive.rs"]
mod archive;
#[path = "word_history/boundary.rs"]
mod boundary;
#[path = "word_history/capacity.rs"]
mod capacity;
#[path = "word_history/process.rs"]
mod process;
#[path = "word_history/protocol.rs"]
mod protocol;
#[path = "shared_history/checks.rs"]
mod shared;
#[path = "word_history/snapshots.rs"]
mod snapshots;
fn text(p: &mut Provider) -> Result<String> {
    Ok(p.cmd("document.text", json!({}))?["text"]
        .as_str()
        .ok_or("Document text missing")?
        .to_owned())
}
fn capture(p: &mut Provider, label: &str) -> Result<Value> {
    p.cmd("file.history", json!({"action":"capture","label":label}))
}
fn owner(p: &mut Provider) -> Result<Value> {
    p.cmd("file.history", json!({"action":"list"}))
}
fn request(owner: &Value, id: &Value) -> Value {
    json!({"action":"restore","id":id,"document":owner["document"],"revision":owner["revision"]})
}
fn lifecycle(
    o: &Options,
    source: &Path,
    archive: &Path,
    facts: &mut Vec<Value>,
) -> Result<Vec<&'static str>> {
    let mut checks = Vec::new();
    let mut first = Provider::start(&o.writer, &o.output, 0)?;
    let (source_hash, original_id, newer_id) = snapshots::capture_versions(&mut first, source)?;
    first.close()?;
    facts.append(&mut first.facts);
    checks
        .push("Explicit captures preserve dirty/path/source facts and stable distinct identities");
    let mut second = Provider::start(&o.writer, &o.output, 1)?;
    snapshots::reopen(&mut second, &mut checks, source, &original_id, newer_id)?;
    let (before, restore) =
        snapshots::dirty(&mut second, &mut checks, source, &source_hash, &original_id)?;
    snapshots::restore(&mut second, &mut checks, restore, &before)?;
    snapshots::stale(&mut second, &mut checks, before, &original_id)?;
    archive::lock(&mut second, archive, &mut checks)?;
    archive::special_entry(&mut second, archive, &mut checks)?;
    archive::protect(&mut second, archive)?;
    second.close()?;
    facts.append(&mut second.facts);
    checks.push("Protected capture encrypts earlier snapshots and labels");
    archive::reopen(o, (source, archive), original_id, facts, &mut checks)?;
    shared::verify(
        source,
        archive,
        &source_hash,
        "Source/private permissions changed",
    )?;
    checks.push("All sessions retain source bytes, private permissions and no abandoned staging");
    Ok(checks)
}
fn main() -> Result<()> {
    let o = boundary::options()?;
    if !o.inside {
        return boundary::outer(o);
    }
    ensure(
        lumen_office_workflows::real_uid() != 0
            && env::var("HOME")? == "/home/fixture"
            && !Path::new("/.old-root").exists(),
        "Private fixture identity required",
    )?;
    let source = o.output.join("document.docx");
    let archive = o.output.join(".document.docx.lumen-history/archive");
    let mut facts = Vec::new();
    let checks = if o.capacity {
        capacity::capacity(&o, &source, &archive, &mut facts)?
    } else {
        lifecycle(&o, &source, &archive, &mut facts)?
    };
    shared::verify_logs(&o)?;
    let value = json!({"passed":true,"checks":checks,"transactions":facts,
          "sourceSha256":digest(&source)?,
          "scope":if o.capacity{"Actual installed history byte capacity"}else{
          "Actual installed headless provider lifecycle; no native browser/physical restore button \
           or other provider capability claim"}});
    fs::write(
        o.output.join("result.json"),
        format!("{}\n", serde_json::to_string_pretty(&value)?),
    )?;
    println!("{}", json!({"passed":true,"checks":checks.len()}));
    Ok(())
}
