//! Private native Quick Look and Files action dispatch through physical controls.
use lumen_preview_input_fixtures::{
    Raster, Result, Session, copy_tree, ensure, fail, pause, round, s, sha_bytes, sha_file, wait,
};
use observer::{image, observer, records, uri};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, BufRead, Write},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};
#[path = "../../../fixture-support/display/pointer.rs"]
mod pointer;
use pointer::Opt;
use observer::descendants;
use lumen_preview_input_fixtures::preview_node as node;
struct Test {
    f: Session,
    o: Opt,
    one: PathBuf,
    two: PathBuf,
    docs: PathBuf,
    qml: PathBuf,
    pointer: usize,
    shell: u32,
    checks: Vec<&'static str>,
}
fn setup(o: Opt) -> Result<Test> {
    let mut f = Session::new(&o.output, &o.launcher, &o.sway, "lumen-preview-actions-")?;
    let (out, open, context) = setup::observers(&o, &mut f)?;
    let (docs, one, two) = setup::documents(&mut f, &open)?;
    setup::instrument(&mut f, &out, &context)?;
    let qml = setup::write_shell(&out, &docs)?;
    let (pointer, shell_pid) = setup::launch(&o, &mut f, &out, &qml)?;
    let t = Test {
        f,
        o,
        one,
        two,
        docs,
        qml,
        pointer,
        shell: shell_pid,
        checks: Vec::new(),
    };
    wait("Files ready", 12, || {
        Ok(t.state()?["ready"].as_bool().filter(|v| *v))
    })?;
    Ok(t)
}
struct Paused(Process);
impl Drop for Paused {
    fn drop(&mut self) {
        let _ = self.0.send(libc::SIGCONT);
    }
}
fn test(t: &mut Test) -> Result<()> {
    let one = t.one.clone();
    let two = t.two.clone();
    let docs = t.docs.clone();
    let replacement = quick_actions(t, &one, &two, &docs)?;
    context_actions(t, &two)?;
    files_actions(t, &one, &two, &replacement)?;
    ensure(t.checks.len() == 10, "Preview actions check count changed")?;
    let result = json!({"passed":true,"checks":t.checks,"launcher":s(&t.o.launcher),"sway":s(&t.o.sway),
            "effects":t.o.effects,"externalOpenBoundary":
                "Predispatch captured identity only; an external handler may later reopen its original path."});
    fs::write(
        t.f.out.join("result.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    println!("{result}");
    Ok(())
}
fn main() {
    let result = (|| -> Result<()> {
        let name = env::args_os()
            .next()
            .and_then(|v| PathBuf::from(v).file_name().map(|s| s.to_owned()));
        if name.is_some_and(|v| v == "xdg-open" || v == "private-context-observer") {
            return observer();
        }
        let mut t = setup(Opt::parse("actions argument")?)?;
        test(&mut t)
    })();
    if let Err(e) = result {
        eprintln!("Preview actions fixture: {e}");
        std::process::exit(1)
    }
}
#[path = "actions/context.rs"]
mod context;
#[path = "actions/controls.rs"]
mod controls;
#[path = "actions/files.rs"]
mod files;
#[path = "actions/observer.rs"]
mod observer;
#[path = "actions/quick.rs"]
mod quick;
#[path = "actions/setup.rs"]
mod setup;

fn quick_actions(
    t: &mut Test,
    one: &std::path::Path,
    two: &std::path::Path,
    docs: &std::path::Path,
) -> Result<PathBuf> {
    quick::open(t, one)?;

    let replacement = quick::reject_replaced(t, one, docs)?;

    quick::held_pointer(t, one, two)?;

    quick::open_with(t, two)?;

    quick::stale_chooser(t, two, &replacement)?;

    Ok(replacement)
}

fn context_actions(t: &mut Test, two: &std::path::Path) -> Result<()> {
    let hash = context::copy_text(t, two)?;

    let (helper, preserved) = context::cancel(t)?;

    context::verify_cancel(t, &preserved, helper)?;

    context::extract(t, &hash)?;

    Ok(())
}

fn files_actions(
    t: &mut Test,
    one: &std::path::Path,
    two: &std::path::Path,
    replacement: &std::path::Path,
) -> Result<()> {
    files::choose(t, one)?;

    let paused = files::pause_helper(t)?;

    files::replace(t, one, replacement, paused)?;

    files::refresh(t, two)?;

    files::open(t, two)?;

    Ok(())
}

#[path = "../../../fixture-support/display/pinned.rs"]
mod pinned;
use pinned::Process;
