//! Physical clock toggle in an isolated full desktop shell.
use lumen_native_input_fixtures::{
    Result, Session, copy_tree, ensure, fail, s, sha_bytes, sha_file, wait,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{self, BufRead},
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};
use zbus::blocking::{Connection, Proxy};
#[derive(Clone)]
struct Opt {
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    atspi: PathBuf,
    output: PathBuf,
    source: PathBuf,
    egl: Option<PathBuf>,
    effects: bool,
    inside: bool,
    parent_net: Option<String>,
    revision: Option<String>,
}
fn calendar() -> Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let r: Value = serde_json::from_str(&line)?;
    ensure(
        ["list", "load", "sync"].contains(&r["action"].as_str().unwrap_or("")),
        "Calendar action",
    )?;
    let d = r["selectedDate"].as_str().unwrap_or("2026-10-20");
    let e = json!({"id":"synthetic-event","title":"Synthetic clock appointment","date":d,"endDate":d,
            "startTime":"12:00","endTime":"13:00","allDay":false,"provider":"Fixture","calendar":"Local"});
    println!(
        "{}",
        json!({"configured":true,"events":[e.clone()],"monthEvents":[e],"days":[d],"total":1,"providers":[],
                "month":r["month"],"date":d})
    );
    Ok(())
}
use sandbox::outer;
fn connect_bus(address: &str) -> Result<Connection> {
    Ok(zbus::blocking::connection::Builder::address(address)?.build()?)
}
fn owner(bus: &Connection, name: &str) -> Result<bool> {
    let p = Proxy::new(
        bus,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    Ok(p.call("NameHasOwner", &(name,))?)
}
fn patch(
    path: &Path,
    needle: &str,
    replacement: &str,
    manifest: &Path,
    description: &str,
    matches: usize,
) -> Result<()> {
    let old = fs::read_to_string(path)?;
    ensure(
        old.matches(needle).count() == matches,
        format!("QML patch points: {}", path.display()),
    )?;
    let new = old.replace(needle, replacement);
    ensure(new.replace(replacement, needle) == old, "QML roundtrip")?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    fs::write(path, &new)?;
    fs::write(
        manifest,
        serde_json::to_vec_pretty(
            &json!({"originalSha256":sha_bytes(old.as_bytes()),"modifiedSha256":sha_bytes(new.as_bytes()),
                    "transformation":description,"matches":matches,"roundtrip":true}),
        )?,
    )?;
    Ok(())
}
struct Clock {
    f: Session,
    o: Opt,
    source: PathBuf,
    pointer: usize,
    client: u32,
    bus: Connection,
    checks: Vec<&'static str>,
}
impl Clock {
    fn run(&mut self) -> Result<()> {
        let id = self.focus_target()?;
        self.start_service()?;
        let notice = self.send_notification()?;
        self.toggle()?;
        self.dismiss_outside(id)?;
        self.dismiss_escape(id)?;
        self.verify_notification(notice)?;
        self.check_effects()?;
        self.report()?;
        Ok(())
    }
}
fn inner(o: Opt) -> Result<()> {
    sandbox::isolation(&o)?;
    let out = PathBuf::from("/artifacts");
    sandbox::graphics(&o, &out)?;
    let mut f = Session::existing(&out, &o.launcher, &o.sway, "lumen-clock-native-")?;
    session::start(&o, &mut f)?;
    let bus = session::connect(&mut f)?;
    let a11y = Proxy::new(&bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus")?;
    let address: String = a11y.call("GetAddress", &())?;
    ensure(
        address.starts_with(&format!("unix:path={}/", f.root.path().display())),
        "Accessibility bus escaped private runtime",
    )?;
    f.set("AT_SPI_BUS_ADDRESS", address.clone());
    let _registry = session::registry(&o, &mut f, &address)?;
    let source = prepare_shell(&out, &mut f)?;
    let (pointer, client) = session::launch(&o, &out, &mut f, &source)?;
    let mut clock = Clock {
        f,
        o,
        source,
        pointer,
        client,
        bus,
        checks: Vec::new(),
    };
    let result = clock.run();
    fs::write(
        clock.f.out.join("child-status-before-cleanup.json"),
        serde_json::to_vec_pretty(&clock.f.process_status())?,
    )?;
    result
}
fn main() {
    let result = (|| -> Result<()> {
        if env::args_os()
            .next()
            .and_then(|x| PathBuf::from(x).file_name().map(|v| v.to_owned()))
            .is_some_and(|v| v == "calendar-provider")
        {
            return calendar();
        }
        let o = Opt::parse()?;
        if o.inside { inner(o) } else { outer(o) }
    })();
    if let Err(e) = result {
        eprintln!("Clock native fixture: {e}");
        std::process::exit(1)
    }
}
#[path = "clock/arguments.rs"]
mod arguments;
#[path = "clock/assets.rs"]
mod assets;
#[path = "clock/client.rs"]
mod client;
#[path = "clock/focus.rs"]
mod focus;
#[path = "clock/notify.rs"]
mod notify;
#[path = "clock/sandbox.rs"]
mod sandbox;
#[path = "clock/session.rs"]
mod session;

fn prepare_shell(out: &std::path::Path, f: &mut Session) -> Result<PathBuf> {
    let (assets, source) = assets::copy(out, f)?;

    f.call(
        "lumen-fixture-providers",
        &["isolate", &s(&source), &s(out)],
    )?;
    f.set("LUMEN_NEARBY_SHARING_PROVIDER", "");
    assets::probe(out, &source)?;

    assets::append_observer(out, &source)?;

    assets::calendar(out, &source)?;

    assets::settings(f, &assets)?;

    Ok(source)
}
