//! Native mixed-output scale geometry, paint, and positive input acceptance.
use lumen_display_visual_fixtures::{
    Raster, Result, Session, copy_tree, ensure, fail, integer, number, round, s, sha_assets,
    sha_bytes, wait,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

struct Options {
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
    pointer: PathBuf,
    effects: bool,
    source: PathBuf,
}
impl Options {
    fn parse() -> Result<Self> {
        let mut launcher = None;
        let mut sway = None;
        let mut output = None;
        let mut pointer = PathBuf::from("wlrctl");
        let mut effects = false;
        let mut source = env::current_dir()?.join("res/lumen-desktop");
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--launcher") => {
                    launcher = Some(PathBuf::from(next_path(&mut args, "Missing launcher")?))
                }
                Some("--sway") => sway = Some(PathBuf::from(next_path(&mut args, "Missing Sway")?)),
                Some("--output") => {
                    output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
                }
                Some("--pointer-tool") => {
                    pointer = PathBuf::from(args.next().ok_or("Missing pointer")?)
                }
                Some("--source") => source = PathBuf::from(args.next().ok_or("Missing source")?),
                Some("--effects") => effects = true,
                _ => return Err(fail("Unknown mixed-output option")),
            }
        }
        Self::finish((launcher, sway), output, pointer, effects, source)
    }
    fn finish(
        (launcher, sway): (Option<PathBuf>, Option<PathBuf>),
        output: Option<PathBuf>,
        pointer: PathBuf,
        effects: bool,
        source: PathBuf,
    ) -> Result<Self> {
        let output = output.ok_or("--output required")?;
        Ok(Self {
            launcher: launcher.ok_or("--launcher required")?,
            sway: sway.ok_or("--sway required")?,
            output: if output.is_absolute() {
                output
            } else {
                env::current_dir()?.join(output)
            },
            pointer,
            effects,
            source,
        })
    }
}
#[derive(Clone, Copy)]
struct Subject<'a> {
    kind: &'a str,
    title: &'a str,
    identity: i64,
}
struct Output<'a> {
    output: &'a str,
    scale: f64,
    display: &'a Value,
}
fn state(f: &Session, qml: &Path) -> Result<Value> {
    serde_json::from_str(&f.call(
        "quickshell",
        &["-p", &s(qml), "ipc", "call", "scale", "state"],
    )?)
    .map_err(Into::into)
}
fn open(f: &Session, qml: &Path, kind: &str) -> Result<()> {
    f.call(
        "quickshell",
        &["-p", &s(qml), "ipc", "call", "scale", "openWindow", kind],
    )?;
    Ok(())
}
fn output_map(f: &Session) -> Result<BTreeMap<String, Value>> {
    Ok(f.outputs()?
        .into_iter()
        .filter_map(|v| v["name"].as_str().map(|n| (n.to_owned(), v.clone())))
        .collect())
}
fn click(f: &mut Session, pointer: usize, x: f64, y: f64) -> Result<()> {
    f.ipc(&format!("seat seat0 cursor set {} {}", round(x), round(y)))?;
    f.write(pointer, "m 0 0\np\nr\n")
}
fn logical(state: &Value) -> Value {
    json!({"icon":state["icon"],"label":state["label"],"action":state["action"],"help":state["help"]})
}

fn next_path(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
    message: &'static str,
) -> Result<std::ffi::OsString> {
    Ok(args.next().ok_or(message)?)
}
#[path = "mixed-output/cases.rs"]
mod cases;
#[path = "mixed-output/input.rs"]
mod input;
#[path = "mixed-output/paint.rs"]
mod paint;
#[path = "mixed-output/setup.rs"]
mod setup;
fn run(opt: Options) -> Result<()> {
    let mut f = Session::new(&opt.output, &opt.launcher, &opt.sway, "lumen-mixed-scale-")?;

    let (repo, assets, qml, config_path) = setup::prepare(&mut f, &opt)?;
    let result = (|| -> Result<Value> {
        let pointer = setup::launch(&mut f, &opt, &config_path, &qml)?;
        let records = cases::collect(&mut f, pointer, &qml)?;
        let source = f.call("git", &["-C", &s(&repo), "rev-parse", "HEAD"])?;
        Ok(json!({"passed":true,"cases":records,"source":source,
                "launcher":s(&opt.launcher),"compositor":s(&opt.sway),
                "fixtureSha256":sha_bytes(include_bytes!("mixed-output.rs")),
                "moduleHashes":{
                    "cases":sha_bytes(include_bytes!("mixed-output/cases.rs")),
                    "input":sha_bytes(include_bytes!("mixed-output/input.rs")),
                    "paint":sha_bytes(include_bytes!("mixed-output/paint.rs")),
                    "setup":sha_bytes(include_bytes!("mixed-output/setup.rs"))},
                "assetsSha256":sha_assets(&assets)?,
                "scope":"Qt software content on native mixed-scale compositor outputs; \
                engineering geometry/input invariants"}))
    })();
    fs::write(
        f.out.join("process-status.json"),
        serde_json::to_string_pretty(&f.process_status())?,
    )?;
    if let Ok(value) = &result {
        fs::write(
            f.out.join("result.json"),
            serde_json::to_string_pretty(value)?,
        )?;
    }
    result.map(|_| ())
}
fn main() {
    if let Err(error) = Options::parse().and_then(run) {
        eprintln!("mixed output: {error}");
        std::process::exit(1)
    }
}
