//! Actual shortcut edit transport with immutable module-generated configurations.
use lumen_files_share_menu_fixture::*;
use serde_json::{Value, json};
use settings::native_bindings;
use std::os::unix::fs::PermissionsExt;
use std::{
    env, fs,
    io::{Read, Write},
    os::unix::{fs::symlink, net::UnixListener},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
fn load(path: impl AsRef<Path>) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn store(path: impl AsRef<Path>, value: &Value) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
use backend::compositor;
use backend::provider;
use settings::activate;
use settings::invoke;
use settings::publish;
fn run(options: &Options) -> Result<()> {
    let manifest_path = immutable(
        options
            .window_source
            .as_ref()
            .ok_or("Immutable module fixture manifest required")?,
    )?;
    let manifest = load(&manifest_path)?;
    let helper = manifest["helper"].as_str().ok_or("Helper")?;
    immutable(Path::new(helper))?;
    let validator = manifest["validator"].as_str().ok_or("Validator")?;
    immutable(Path::new(validator))?;
    let root = &options.output;
    let socket = setup::install(&manifest, validator, root)?;
    let mut values = setup::environment(options, &manifest_path, root, &socket)?;
    let config = root.join("config/lumen-desktop");
    let initial = &manifest["states"][0];
    let refused = setup::read_only(&manifest, (helper, root), &values, &config, initial)?;
    let mut evidence = vec![json!({"case":"read-only opt-in","response":refused})];
    let editor = Editor {
        manifest: &manifest,
        helper,
        root,
        values: &values,
        config: &config,
        initial,
    };
    let default_bundle = verify_edits(&editor, &mut evidence)?;
    verify_runtime(&editor, &mut evidence, &default_bundle)?;
    ui::prepare(helper, root, &mut values, &evidence)?;
    ui::render(&manifest, root, &values, &config, initial)?;
    ui::report(&manifest_path, root, &evidence)
}
fn main() -> Result<()> {
    if env::args().next().as_deref().is_some_and(|name| {
        Path::new(name)
            .file_name()
            .is_some_and(|n| n == "lumen-nix-settings")
    }) {
        return provider();
    }
    let options = options()?;
    if !options.inside {
        return outer(&options);
    }
    if options.run {
        run(&options)
    } else {
        inner_with_timeout(&options, 60)
    }
}
#[path = "lumen-shortcut-editor-fixture/backend.rs"]
mod backend;
#[path = "lumen-shortcut-editor-fixture/settings.rs"]
mod settings;

fn request(action: &str, chord: Value, generation: Value) -> Value {
    json!({"action":action,"id":"window.fullscreen.toggle","chord":chord,"generation":generation})
}

struct Editor<'a> {
    manifest: &'a Value,
    helper: &'a str,
    root: &'a Path,
    values: &'a std::collections::BTreeMap<String, String>,
    config: &'a Path,
    initial: &'a Value,
}

fn verify_edits(editor: &Editor, evidence: &mut Vec<Value>) -> Result<Value> {
    edits::invalid(editor, evidence)?;
    edits::security(editor, evidence)?;
    edits::physical(editor, evidence)?;
    edits::mutations(editor, evidence)?;
    let (default_bundle, new_bundle) = edits::bundles(editor)?;
    rollback::refusals(editor, evidence, &default_bundle)?;
    rollback::malformed(editor, evidence, &default_bundle, &new_bundle)?;
    Ok(default_bundle)
}

fn verify_runtime(
    editor: &Editor,
    evidence: &mut Vec<Value>,
    default_bundle: &Value,
) -> Result<()> {
    runtime::bad_registry(editor, evidence)?;
    runtime::registry(editor, evidence)?;
    runtime::unconfirmed(editor, evidence)?;
    let record = editor
        .root
        .join("runtime/lumen-desktop/shortcuts-runtime.json");
    runtime::stale(editor, evidence, &record)?;
    runtime::permissions(editor, evidence, &record)?;
    runtime::links(editor, evidence, &record)?;
    descriptors::unreadable(editor, evidence)?;
    descriptors::declarative(editor, evidence, default_bundle)?;
    descriptors::witness(editor, evidence, &record)?;
    let (transaction, lock) = descriptors::contention(editor, evidence)?;
    descriptors::permissions(editor, evidence, &transaction, &lock)?;
    descriptors::links(editor, evidence, &transaction, &lock)?;
    Ok(())
}
#[path = "lumen-shortcut-editor-fixture/descriptors.rs"]
mod descriptors;
#[path = "lumen-shortcut-editor-fixture/edits.rs"]
mod edits;
#[path = "lumen-shortcut-editor-fixture/rollback.rs"]
mod rollback;
#[path = "lumen-shortcut-editor-fixture/runtime.rs"]
mod runtime;
#[path = "lumen-shortcut-editor-fixture/setup.rs"]
mod setup;
#[path = "lumen-shortcut-editor-fixture/ui.rs"]
mod ui;
