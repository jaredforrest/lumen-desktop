//! Installed durable history lifecycle in an owned disposable stdio boundary.
use lumen_office_workflows::{Result, ensure, error};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{fs::PermissionsExt, process::CommandExt},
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
    app: String,
}
use boundary::options;
struct Provider {
    tool: &'static str,
    child: Child,
    serial: u64,
    index: usize,
    facts: Vec<Value>,
    closed: bool,
}
#[path = "durable/archive.rs"]
mod archive;
#[path = "durable/boundary.rs"]
mod boundary;
#[path = "durable/process.rs"]
mod process;
#[path = "durable/protocol.rs"]
mod protocol;
#[path = "shared_history/checks.rs"]
mod shared;
#[path = "durable/snapshots.rs"]
mod snapshots;
fn capture(p: &mut Provider, label: &str) -> Result<Value> {
    p.cmd("file.history", json!({"action":"capture","label":label}))
}
fn owner(p: &mut Provider) -> Result<Value> {
    p.cmd("file.history", json!({"action":"list"}))
}
fn request(owner: &Value, id: &Value) -> Value {
    json!({"action":"restore","id":id,"document":owner["document"],"revision":owner["revision"]})
}
fn edit(p: &mut Provider, app: &str, text: &str) -> Result<()> {
    if app == "sheet" {
        p.cmd("cell.set", json!({"cell":"A1","input":text}))?;
    } else {
        p.cmd("slide.notes", json!({"index":0,"text":text}))?;
    }
    Ok(())
}
fn inspect(p: &mut Provider) -> Result<Value> {
    p.cmd("document.inspect", json!({}))
}
// A disposable explicit capture reads the complete provider snapshot representation. This
// preserves embedded payloads that an outline or exported compatibility format would omit.
// It changes history only; identity, revision, dirty state and source bytes must remain fixed.
fn projection(p: &mut Provider, archive: &Path) -> Result<Value> {
    let before = inspect(p)?;
    let rows = capture(p, "Fixture semantic projection")?;
    let id = &rows["versions"][0]["id"];
    let value: Value = serde_json::from_slice(&fs::read(archive)?)?;
    let document = value["versions"]
        .as_array()
        .ok_or("Archive versions missing")?
        .iter()
        .find(|v| &v["id"] == id)
        .ok_or("Captured projection missing")?["document"]
        .clone();
    ensure(
        inspect(p)? == before,
        "Projection capture changed working facts",
    )?;
    Ok(document)
}
fn lifecycle(
    o: &Options,
    source: &Path,
    archive: &Path,
    facts: &mut Vec<Value>,
) -> Result<Vec<&'static str>> {
    let mut checks = Vec::new();
    let mut first = Provider::start(&o.writer, &o.output, 0, &o.app)?;
    snapshots::prepare(&mut first, o, source)?;
    let source_hash = digest(source)?;
    let (original, original_id, newer_id) =
        snapshots::capture_versions(&mut first, o, source, archive, &source_hash)?;
    first.close()?;
    facts.append(&mut first.facts);
    checks.push("Full semantic captures preserve working/source facts and distinct identities");
    let mut second = Provider::start(&o.writer, &o.output, 1, &o.app)?;
    snapshots::verify_versions(&mut second, source, &original_id, &newer_id, &mut checks)?;
    let (before, restore) = snapshots::refuse_dirty(
        &mut second,
        archive,
        &mut checks,
        (o, source, &source_hash),
        &original_id,
    )?;
    snapshots::restore(
        &mut second,
        archive,
        &mut checks,
        restore,
        (original, &before),
    )?;
    snapshots::stale(&mut second, archive, &mut checks, o, (before, &original_id))?;
    archive::exercise(&mut second, archive, &mut checks)?;
    second.close()?;
    facts.append(&mut second.facts);
    checks.push(
        "Explicit archive password encrypts prior content and labels without encrypting source",
    );
    archive::reopen(o, (source, archive), &original_id, facts, &mut checks)?;
    shared::verify(
        source,
        archive,
        &source_hash,
        "Source or private permissions changed",
    )?;
    checks.push("All independent sessions preserve source bytes, private permissions and no abandoned staging");
    Ok(checks)
}
fn main() -> Result<()> {
    let o = options()?;
    if !o.inside {
        return boundary::outer(o);
    }
    ensure(
        lumen_office_workflows::real_uid() != 0
            && env::var("HOME")? == "/home/fixture"
            && !Path::new("/.old-root").exists(),
        "Private fixture identity required",
    )?;
    let name = if o.app == "sheet" {
        "document.xlsx"
    } else {
        "document.deckcraft"
    };
    let source = o.output.join(name);
    let archive = o.output.join(format!(".{name}.lumen-history/archive"));
    let mut facts = Vec::new();
    let checks = lifecycle(&o, &source, &archive, &mut facts)?;
    shared::verify_logs(&o)?;
    fs::write(
        o.output.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"passed":true,"app":o.app,"checks":checks,"transactions":facts,
                  "sourceSha256":digest(&source)?,
                  "scope":"Installed disposable stdio provider lifecycle and full semantic archive projections, \
                    including only corpus features created here. Embedded binary representation is covered \
                    separately by provider unit tests. No native UI or reference visual parity claim."})
            )?
        ),
    )?;
    println!("{}", json!({"passed":true,"checks":checks.len()}));
    Ok(())
}
