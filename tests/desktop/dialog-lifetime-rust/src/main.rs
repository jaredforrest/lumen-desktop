//! Private empty/live-dialog compositor shutdown and restart acceptance.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn fail(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}
fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(fail(message))
    }
}
struct Options {
    sway: PathBuf,
    client: PathBuf,
    output: PathBuf,
    effects: bool,
    inside: bool,
}
use session::{options, outer};
fn wait<T>(description: &str, mut probe: impl FnMut() -> Result<Option<T>>) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        if let Some(value) = probe()? {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            return Err(fail(format!("Dialog lifetime timeout: {description}")));
        }
        thread::sleep(Duration::from_millis(30));
    }
}
fn first_match(folder: &Path, prefix: &str) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(prefix))
        }))
}
fn first_wayland(folder: &Path) -> Result<Option<PathBuf>> {
    Ok(fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy();
                name.starts_with("wayland-") && !name.ends_with(".lock")
            })
        }))
}
struct Children(Vec<Child>);
fn query(swaymsg: &Path, envs: &BTreeMap<String, String>, kind: &str) -> Result<Value> {
    let output = Command::new("timeout")
        .arg("4s")
        .arg(swaymsg)
        .args(["-r", "-t", kind])
        .env_clear()
        .envs(envs)
        .output()?;
    require(
        output.status.success(),
        &format!(
            "swaymsg {kind} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    Ok(serde_json::from_slice(&output.stdout)?)
}
fn nodes<'a>(root: &'a Value, output: &mut Vec<&'a Value>) {
    output.push(root);
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = root[key].as_array() {
            for child in children {
                nodes(child, output);
            }
        }
    }
}
fn snapshot(swaymsg: &Path, envs: &BTreeMap<String, String>) -> Result<Vec<Value>> {
    let tree = query(swaymsg, envs, "get_tree")?;
    let mut found = Vec::new();
    nodes(&tree, &mut found);
    Ok(found.into_iter().cloned().collect())
}
fn inner(options: &Options) -> Result<()> {
    let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR missing")?);
    let mut envs = env::vars().collect::<BTreeMap<_, _>>();
    let swaymsg = options
        .sway
        .parent()
        .ok_or("Sway parent missing")?
        .join("swaymsg");
    let config = PathBuf::from(env::var_os("HOME").ok_or("HOME missing")?).join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 800x600\nxwayland disable\nseat seat0 fallback true\n",
    )?;
    let mut children = Children(Vec::new());
    let mut checks = Vec::new();
    for cycle in ["empty", "live-dialog", "restart"] {
        let (compositor, socket, wayland) = cycle::start(
            options,
            (cycle, &runtime),
            &mut envs,
            (&swaymsg, &config),
            &mut children,
        )?;
        if cycle == "live-dialog" {
            let client = cycle::open_dialog(options, cycle, &envs, &swaymsg, &mut children)?;
            cycle::shutdown(
                "Live-dialog compositor shutdown failed",
                options,
                cycle,
                &mut children,
                Compositor {
                    compositor,
                    socket: &socket,
                    wayland: &wayland,
                },
            )?;
            children.0[client].stdin.take();
            children.wait(client, 4)?;
        } else {
            cycle::shutdown(
                "Compositor shutdown failed",
                options,
                cycle,
                &mut children,
                Compositor {
                    compositor,
                    socket: &socket,
                    wayland: &wayland,
                },
            )?;
        }
        checks.push(format!(
            "{cycle}: clean exit, both native endpoints removed"
        ));
    }
    cycle::report(options, &mut checks)?;
    Ok(())
}
fn main() {
    let result = options().and_then(|options| {
        if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    });
    if let Err(error) = result {
        eprintln!("dialog lifetime: {error}");
        std::process::exit(1);
    }
}
mod children;
mod cycle;
mod session;

struct Compositor<'a> {
    compositor: usize,
    socket: &'a std::path::Path,
    wayland: &'a std::path::Path,
}

#[path = "../../fixture-support/display/pinned.rs"]
mod pinned;
