//! Exercise the real Rust settings transaction against the actual Nix schema.
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}
use transactions::{invoke, reject, reject_shortcut};
fn main() -> Result<()> {
    if env::args().nth(1).as_deref() == Some("queue") {
        fs::write(
            env::var_os("LUMEN_QUEUE_PROOF").ok_or("No queue proof")?,
            "queued",
        )?;
        if env::var_os("LUMEN_QUEUE_FAILURE_FILE").is_some_and(|path| Path::new(&path).exists()) {
            println!("{{\"error\":\"fixture worker unavailable\"}}");
            std::process::exit(1);
        }
        println!("{{}}");
        return Ok(());
    }
    let mut args = env::args().skip(1);
    let runtime = PathBuf::from(args.next().ok_or("Expected Rust settings executable")?);
    let schema = fs::canonicalize(args.next().ok_or("Expected Nix schema")?)?;
    let nixpkgs = fs::canonicalize(args.next().ok_or("Expected nixpkgs path")?)?;
    require(args.next().is_none(), "Unexpected argument")?;
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let root = env::temp_dir().join(format!("lumen-settings-{}-{unique}", std::process::id()));
    fs::create_dir(&root)?;
    let result = run(&runtime, &schema, &nixpkgs, &root);
    fs::remove_dir_all(&root)?;
    result
}
#[derive(Clone, Copy)]
struct Settings<'a> {
    runtime: &'a Path,
    root: &'a Path,
    source: &'a Path,
    builder: &'a Path,
}
fn run(runtime: &Path, schema: &Path, nixpkgs: &Path, root: &Path) -> Result<()> {
    let source = root.join("desktop.nix");
    fs::write(&source, "{ }\n")?;
    let builder = root.join("builder.nix");
    fs::write(
        &builder,
        format!(
            "{{ source }}: let pkgs = import {} {{ }}; in pkgs.writeTextDir \"settings.json\" (builtins.toJSON (import \
                {} {{ inherit (pkgs) lib; values = import (builtins.toPath source); }}))\n",
            nixpkgs.display(),
            schema.display()
        ),
    )?;
    let settings = Settings {
        runtime,
        root,
        source: &source,
        builder: &builder,
    };
    settings::geometry(settings)?;
    let current = root.join("runtime/lumen-nix-settings/current");
    let empty = json!({"rebindings":{}});
    let mapped = json!({"rebindings":{"window.fullscreen.toggle":"Mod4+Control+x"}});
    settings::shortcuts(settings, &empty, &mapped)?;
    settings::restore(settings, &current, &mapped)?;
    settings::disable(settings, &empty, &mapped)?;
    asynchronous_contract(runtime, root, &source, &builder)?;
    println!(
        "Rust settings transaction retained owned geometry opt-in through unrelated edit and runtime loss"
    );
    Ok(())
}
use asynchronous::asynchronous_contract;
mod asynchronous;
mod settings;
mod transactions;
