//! Private software acceptance of the real chooser, process events and failures.
use lumen_files_share_menu_fixture::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::{env, fs, os::unix::fs::MetadataExt, path::Path, process::Command};
fn run(options: &Options) -> Result<()> {
    let mut values = environment(options)?;
    let out = &options.output;
    let assets = out.join("assets");
    copy_tree(Path::new("/source/res/lumen-desktop"), &assets)?;
    let mut seams = vec![];
    let helper = env::current_exe()?
        .parent()
        .unwrap()
        .join("lumen-share-qml-helper");
    let state_path = patch(&assets, &mut seams, &helper)?;
    let (original, intent) = selection()?;
    let palette: Value =
        serde_json::from_slice(&fs::read(assets.join("appearance/palette.json"))?)?;
    let mut records = vec![];
    exercise_chooser(&mut values, out, &original, &intent, &palette, &mut records)?;
    startup::remove_helper(&mut seams, &helper, &state_path)?;
    startup::startup_failure(&values, out)?;
    fs::write(
        out.join("fixture-seams.json"),
        serde_json::to_vec_pretty(&seams)?,
    )?;
    fs::write(
        out.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"cases":records,
                    "scope":"Software chooser and actual Process event acceptance; no transport or native claim"}),
        )?,
    )?;
    Ok(())
}
fn main() {
    let result = (|| -> Result<()> {
        let options = options()?;
        if options.run {
            run(&options)
        } else if options.inside {
            inner(&options)
        } else {
            outer(&options)
        }
    })();
    if let Err(e) = result {
        eprintln!("FAIL share chooser: {e}");
        std::process::exit(1)
    }
}
#[path = "lumen-share-destinations-fixture/chooser.rs"]
mod chooser;
#[path = "lumen-share-destinations-fixture/startup.rs"]
mod startup;

fn exercise_chooser(
    values: &mut std::collections::BTreeMap<String, String>,
    out: &Path,
    original: &std::path::Path,
    intent: &Value,
    palette: &Value,
    records: &mut Vec<Value>,
) -> Result<()> {
    for mode in ["light", "dark"] {
        for width in [320, 600] {
            for scale in [1., 1.5] {
                let (case, qml) =
                    chooser::prepare(values, out, intent, palette, mode, width, scale)?;

                let result = chooser::run_case(values, &case, qml)?;

                chooser::verify_requests(original, intent, &case)?;

                chooser::verify_paint(&case)?;

                records.push(result);
            }
        }
    }
    Ok(())
}

fn environment(options: &Options) -> Result<std::collections::BTreeMap<String, String>> {
    let mut values = private_environment()?;
    let installed = launcher_environment(&options.launcher)?;
    for key in [
        "PATH",
        "QML_IMPORT_PATH",
        "QT_PLUGIN_PATH",
        "LUMEN_DESKTOP_ASSETS",
    ] {
        if let Some(v) = installed.get(key) {
            values.insert(key.into(), v.clone());
        }
    }
    values.insert(
        "FONTCONFIG_FILE".into(),
        options.fontconfig.display().to_string(),
    );
    Ok(values)
}

fn patch(
    assets: &std::path::Path,
    seams: &mut Vec<Value>,
    helper: &std::path::Path,
) -> Result<PathBuf> {
    let state_path = assets.join("shell/ShareDestinationsState.qml");
    let before = fs::read_to_string(&state_path)?;
    require(
        before.matches("\"lumen-share-destinations\"").count() == 2,
        "Both registry commands expected",
    )?;
    replace_once(
        &state_path,
        &before,
        &before.replace(
            "\"lumen-share-destinations\"",
            &serde_json::to_string(helper)?,
        ),
        "Disposable helper, never a transport",
        seams,
    )?;
    replace_once(
        &assets.join("shell/AppLaunch.qml"),
        "QtObject {",
        "QtObject {\n    property var recordedCommands:[]",
        "Record commands",
        seams,
    )?;
    replace_once(
        &assets.join("shell/AppLaunch.qml"),
        "function run(command, workingDirectory) {",
        "function run(command, workingDirectory) {\n        \
            recordedCommands=recordedCommands.concat([command]);return;",
        "Never dispatch user data",
        seams,
    )?;
    Ok(state_path)
}

fn selection() -> Result<(PathBuf, Value)> {
    let folder = Path::new("/home/fixture/Documents");
    fs::create_dir(folder)?;
    let original = folder.join("literal $(no-command).txt");
    fs::write(&original, "Original synthetic bytes")?;
    let info = original.metadata()?;
    let intent = json!({"path":folder,"tab":"fixture","selection":[{"path":original,"device":info.dev().to_string(),
                "inode":info.ino().to_string()}]});
    Ok((original, intent))
}
