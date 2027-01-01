//! Actual Quick Look markup gestures, native chooser and immutable image export.
use lumen_preview_input_fixtures::{
    Raster, Result, Session, copy_tree, ensure, fail, keyboard::PhysicalKeyboard, pause, round, s,
    sha_bytes, sha_file, wait,
};
use serde_json::{Value, json};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
struct Opt {
    launcher: PathBuf,
    sway: PathBuf,
    pointer: PathBuf,
    keyboard: PathBuf,
    output: PathBuf,
    effects: bool,
}
#[derive(Default)]
struct Parsed {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    output: Option<PathBuf>,
    effects: bool,
}
impl Opt {
    fn parse() -> Result<Self> {
        let mut parsed = Parsed::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            let mut next = || -> Result<PathBuf> {
                Ok(PathBuf::from(args.next().ok_or("missing argument value")?))
            };
            match arg.to_str() {
                Some("--launcher") => parsed.launcher = Some(next()?),
                Some("--sway") => parsed.sway = Some(next()?),
                Some("--pointer-tool") => parsed.pointer = Some(next()?),
                Some("--keyboard") => parsed.keyboard = Some(next()?),
                Some("--output") => parsed.output = Some(next()?),
                Some("--effects") => parsed.effects = true,
                _ => {
                    return Err(fail(format!(
                        "Unknown markup argument: {}",
                        arg.to_string_lossy()
                    )));
                }
            }
        }
        Self::resolve(parsed)
    }
    fn resolve(parsed: Parsed) -> Result<Self> {
        let Parsed {
            launcher,
            sway,
            pointer,
            keyboard,
            output,
            effects,
        } = parsed;
        Ok(Self {
            launcher: launcher.ok_or("launcher")?,
            sway: sway.ok_or("sway")?,
            pointer: pointer.ok_or("pointer")?,
            keyboard: keyboard.ok_or("keyboard")?,
            output: output.ok_or("output")?,
            effects,
        })
    }
}
use images::{close_colour, oriented, patch};
use lumen_preview_input_fixtures::preview_node as node;
struct Test {
    f: Session,
    o: Opt,
    qml: PathBuf,
    shell: u32,
    pointer: usize,
    keyboard: PhysicalKeyboard,
    source: PathBuf,
    original: Vec<u8>,
    checks: Vec<&'static str>,
}
fn setup(o: Opt) -> Result<Test> {
    let mut f = Session::new(&o.output, &o.launcher, &o.sway, "lumen-markup-native-")?;
    let (source, original) = setup::source(&o, &mut f)?;
    let assets = setup::instrument(&mut f)?;
    let qml = setup::appearance(&mut f, &assets)?;
    let (pointer, keyboard, shell) = setup::launch(&o, &mut f, &qml)?;
    Ok(Test {
        f,
        o,
        qml,
        shell,
        pointer,
        keyboard,
        source,
        original,
        checks: vec![],
    })
}
fn test(t: &mut Test) -> Result<()> {
    let target = exercise_edits(t)?;
    for (extension, orientation) in [("jpg", 6_u16), ("webp", 8_u16)] {
        let (source, before, g) = orientation::open(t, extension, orientation)?;
        let expected = orientation::verify_corners(t, extension, &g)?;
        let export = orientation::export(t, extension, &source, expected)?;
        orientation::verify_file(t, extension, &source, &before, &export)?;
    }
    t.f.capture(&t.f.out.join("final.png"), &["-o", "HEADLESS-1"])?;
    let result = json!({"passed":true,"checks":t.checks,"launcher":s(&t.o.launcher),"effects":t.o.effects,
            "originalSha256":sha_bytes(&t.original),"copySha256":sha_file(&target)?});
    fs::write(
        t.f.out.join("result.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    println!("{result}");
    Ok(())
}
fn main() {
    if let Err(e) = (|| -> Result<()> {
        let mut t = setup(Opt::parse()?)?;
        test(&mut t)
    })() {
        eprintln!("Markup fixture: {e}");
        std::process::exit(1)
    }
}
#[path = "markup/chooser.rs"]
mod chooser;
#[path = "markup/controls.rs"]
mod controls;
#[path = "markup/editing.rs"]
mod editing;
#[path = "markup/images.rs"]
mod images;
#[path = "markup/orientation.rs"]
mod orientation;
#[path = "markup/setup.rs"]
mod setup;

fn exercise_edits(t: &mut Test) -> Result<PathBuf> {
    editing::open(t)?;

    editing::check_runtime(t)?;

    editing::cancel(t)?;

    editing::dismiss_chooser(t)?;

    editing::collision(t)?;

    let target = editing::save(t)?;

    editing::changed_source(t)?;

    let stale = editing::held_chooser(t)?;

    editing::verify_stale(t, &stale)?;

    Ok(target)
}
