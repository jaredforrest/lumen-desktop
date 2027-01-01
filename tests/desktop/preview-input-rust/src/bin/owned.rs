//! Owned Files and Quick Look preview resource lifetime under real decoders.
use lumen_preview_input_fixtures::{
    Raster, Result, Session, copy_tree, ensure, fail, pause, s, sha_bytes, wait,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    io::{BufWriter, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};
struct Opt {
    launcher: PathBuf,
    sway: PathBuf,
    output: PathBuf,
    effects: bool,
}
impl Opt {
    fn parse() -> Result<Self> {
        let mut launcher = None;
        let mut sway = None;
        let mut output = None;
        let mut effects = false;
        let mut a = env::args_os().skip(1);
        while let Some(v) = a.next() {
            match v.to_str() {
                Some("--launcher") => launcher = Some(PathBuf::from(a.next().ok_or("launcher")?)),
                Some("--sway") => sway = Some(PathBuf::from(a.next().ok_or("sway")?)),
                Some("--output") => output = Some(PathBuf::from(a.next().ok_or("output")?)),
                Some("--effects") => effects = true,
                _ => {
                    return Err(fail(format!(
                        "Unknown owned preview argument: {}",
                        v.to_string_lossy()
                    )));
                }
            }
        }
        Ok(Self {
            launcher: launcher.ok_or("launcher required")?,
            sway: sway.ok_or("sway required")?,
            output: output.ok_or("output required")?,
            effects,
        })
    }
}
use media::{find_node, image, stat_start, uri, uri_path, video};
struct Test {
    f: Session,
    docs: PathBuf,
    qml: PathBuf,
    shell: u32,
    paused: HashMap<u32, Process>,
    results: Vec<Value>,
    checks: Vec<&'static str>,
}
use probe::patch_preview;
fn setup(o: Opt) -> Result<Test> {
    let mut f = Session::new(&o.output, &o.launcher, &o.sway, "lumen-owned-preview-")?;
    setup::environment(&o, &mut f)?;
    let (out, assets) = setup::instrument(&o, &mut f)?;
    setup::appearance(&mut f, &assets)?;
    let (docs, qml) = setup::documents(&mut f, &out)?;
    let shell_pid = setup::launch(&o, &mut f, &out, &qml)?;
    let t = Test {
        f,
        docs,
        qml,
        shell: shell_pid,
        paused: HashMap::new(),
        results: Vec::new(),
        checks: Vec::new(),
    };
    t.wait_state("files", "Files ready", |v| v["ready"] == true)?;
    Ok(t)
}
fn run(t: &mut Test) -> Result<()> {
    let out = t.f.out.clone();
    for surface in ["files", "quick"] {
        for kind in ["image", "media"] {
            let target = held::original(t, kind)?;
            held::refresh(t, &target)?;
            let (before, old) = held::begin(t, surface, kind, &target)?;
            let paused = held::pause_files(t, surface)?;
            let new = held::replace(t, kind, &target, &old)?;
            let after = held::release(t, surface, kind)?;
            let pixels = held::sample(t, surface, kind, &out, &after)?;
            t.results.push(json!({"surface":surface,"kind":kind,"oldIdentity":[old.dev(),old.ino()],
                        "newIdentity":[new.dev(),new.ino()],"before":before,"after":after,"pixels":pixels}));
            if let Some(pid) = paused {
                let process = t.paused.get(&pid).ok_or("Missing paused provider")?;
                process.send(libc::SIGCONT)?;
                t.paused.remove(&pid);
            }
        }
    }
    held::verify_replacements(t, &out)?;
    continue_checks(t)?;
    Ok(())
}
fn continue_checks(t: &mut Test) -> Result<()> {
    let out = t.f.out.clone();
    let (quick_resource, obsolete, target, current) = lifetime::current(t)?;
    let files_resource = lifetime::wait_retirement(&obsolete, &current)?;
    lifetime::close(t, &quick_resource)?;
    lifetime::verify_files(t, &out, &obsolete, &current, &files_resource)?;
    let fresh_resource = lifetime::reopen(t, &quick_resource, &target)?;
    lifetime::crash(t, &files_resource)?;
    lifetime::restart(t, &target, &files_resource, &fresh_resource)?;
    let quick_pid = failure::pause_quick(t, &fresh_resource)?;
    failure::check_retired(t, quick_pid)?;
    failure::oversized(t)?;
    pdf_checks(t)?;
    Ok(())
}
use samples::{bmp, bmp_pixel, pdf, resource_pid};
fn pdf_checks(t: &mut Test) -> Result<()> {
    let out = t.f.out.clone();
    let (document, bytes, page, page_resource) = pages::open(t)?;
    pages::release(t, &page_resource)?;
    pages::navigate(t, &out, &page, page_resource)?;
    pages::replace(t, &document, &bytes)?;
    gallery_checks(t)?;
    Ok(())
}
fn gallery_checks(t: &mut Test) -> Result<()> {
    let out = t.f.out.clone();
    let large = gallery::samples(t)?;
    gallery::show(t, &large)?;
    let mut proof = Vec::<Value>::new();
    for surface in ["files", "quick"] {
        let mut previous = Vec::<PathBuf>::new();
        for (path, color, rgb) in &large {
            let resource = gallery::load(t, surface, path, color, &mut previous)?;
            let loaded = gallery::decode(t, surface, (color, rgb), &mut previous, &resource)?;
            let bytes = gallery::working_set(&resource)?;
            proof.push(json!({"surface":surface,"path":s(path),"source":s(&resource),"pixel":rgb,"workingBytes":bytes,
                        "state":loaded}))
        }
    }
    fs::write(
        out.join("gallery-leases.json"),
        serde_json::to_vec_pretty(&proof)?,
    )?;
    t.check(
        "Files and Quick Look decode more than128 MiB of successive gallery inputs with one bounded current resource");
    let (pinned, held, old) = leases::pin_image(t, &large)?;
    let image_retirement = leases::retire_image(t, &large, &pinned, &old, &held)?;
    let (playing, old_media) = leases::play(t)?;
    let held = leases::pin_media(t, &large, &playing, &old_media)?;
    leases::retire_media(
        t,
        &out,
        &large,
        (&held, &image_retirement, &playing),
        &old_media,
    )?;
    leases::report(t, &out)?;
    Ok(())
}
fn main() {
    let result = (|| -> Result<()> {
        let mut t = setup(Opt::parse()?)?;
        run(&mut t)
    })();
    if let Err(e) = result {
        eprintln!("Owned preview fixture: {e}");
        std::process::exit(1)
    }
}
#[path = "owned/control.rs"]
mod control;
#[path = "owned/failure.rs"]
mod failure;
#[path = "owned/gallery.rs"]
mod gallery;
#[path = "owned/held.rs"]
mod held;
#[path = "owned/leases.rs"]
mod leases;
#[path = "owned/lifetime.rs"]
mod lifetime;
#[path = "owned/media.rs"]
mod media;
#[path = "owned/pages.rs"]
mod pages;
#[path = "owned/probe.rs"]
mod probe;
#[path = "owned/samples.rs"]
mod samples;
#[path = "owned/setup.rs"]
mod setup;

#[path = "../../../fixture-support/display/pinned.rs"]
mod pinned;
use pinned::Process;
