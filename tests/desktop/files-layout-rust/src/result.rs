use super::*;

pub(super) fn report(
    fixture: &Fixture,
    checks: &mut Vec<&'static str>,
    value: &Value,
) -> Result<()> {
    let log = fs::read_to_string(fixture.out.join("shell.log"))?;
    require(
        ![
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
        ]
        .iter()
        .any(|m| log.contains(m)),
        &format!("QML errors: {log}"),
    )?;
    for (name, path) in &fixture.folders {
        require(
            fs::read_to_string(Path::new(path).join("selected.txt"))?
                == format!("unchanged fixture {name}"),
            "Fixture file changed",
        )?;
    }
    fs::write(
        fixture.out.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"checks":checks,"final":value,"scope":"Genuine virtual pointer/keyboard in isolated \
                compositor; real disposable Files backend; no live user input or files"}),
        )?,
    )?;
    println!("PASS native Files tab/sidebar pointer and keyboard regression");
    Ok(())
}

pub(super) fn check_log(fixture: &SelectionFixture) -> Result<()> {
    fixture.0.screenshot("selection.png")?;
    let log = fs::read_to_string(fixture.0.out.join("shell.log"))?;
    require(
        ![
            "ReferenceError:",
            "TypeError:",
            "Binding loop",
            "Failed to load configuration",
            "Cannot assign",
            "Accessible attached property must",
        ]
        .iter()
        .any(|marker| log.contains(marker)),
        &format!("QML error: {log}"),
    )?;
    Ok(())
}

pub(super) fn selection(
    options: &Options,
    assets: &std::path::Path,
    fixture: &SelectionFixture,
    checks: &mut Vec<String>,
) -> Result<()> {
    let source = call(
        "git",
        &[
            "-C",
            env::current_dir()?.to_str().ok_or("Source path invalid")?,
            "rev-parse",
            "HEAD",
        ],
        &fixture.0.envs,
    )?;
    let fixture_sha = fixture_hash();
    let mut assets_sha = BTreeMap::new();
    asset_hashes(assets, assets, &mut assets_sha)?;
    fs::write(
        fixture.0.out.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "passed":true,"checks":checks,"source":source,
            "launcher":options.launcher,"sway":options.sway,"effects":options.effects,
            "fixtureSha256":fixture_sha,"assetsSha256":assets_sha,
            "scope":"Installed Files viewport band selection with private file jobs, native pointer and keyboard, \
                session lock and no host files"
        }))?,
    )?;
    println!("PASS native Files viewport band selection regression");
    Ok(())
}

fn asset_hashes(root: &Path, folder: &Path, values: &mut BTreeMap<String, String>) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            asset_hashes(root, &path, values)?;
        } else {
            let relative = path.strip_prefix(root)?.to_string_lossy().into_owned();
            values.insert(relative, hex::encode(Sha256::digest(fs::read(&path)?)));
        }
    }
    Ok(())
}

fn fixture_hash() -> String {
    let fixture_sha = hex::encode(Sha256::digest(
        [
            include_bytes!("main.rs").as_slice(),
            include_bytes!("../../fixture-support/files_session.rs").as_slice(),
            include_bytes!("../../fixture-support/group_cleanup.rs").as_slice(),
            include_bytes!("arguments.rs").as_slice(),
            include_bytes!("band.rs").as_slice(),
            include_bytes!("cancellation.rs").as_slice(),
            include_bytes!("columns.rs").as_slice(),
            include_bytes!("history.rs").as_slice(),
            include_bytes!("history_backend.rs").as_slice(),
            include_bytes!("history_failures.rs").as_slice(),
            include_bytes!("history_setup.rs").as_slice(),
            include_bytes!("history_tabs.rs").as_slice(),
            include_bytes!("navigation.rs").as_slice(),
            include_bytes!("preview.rs").as_slice(),
            include_bytes!("process.rs").as_slice(),
            include_bytes!("range.rs").as_slice(),
            include_bytes!("refresh.rs").as_slice(),
            include_bytes!("replay.rs").as_slice(),
            include_bytes!("result.rs").as_slice(),
            include_bytes!("sandbox.rs").as_slice(),
            include_bytes!("scale.rs").as_slice(),
            include_bytes!("selection.rs").as_slice(),
            include_bytes!("selection_cases.rs").as_slice(),
            include_bytes!("selection_setup.rs").as_slice(),
            include_bytes!("services.rs").as_slice(),
            include_bytes!("setup.rs").as_slice(),
            include_bytes!("sidebar.rs").as_slice(),
            include_bytes!("split.rs").as_slice(),
            include_bytes!("support.rs").as_slice(),
            include_bytes!("tabs.rs").as_slice(),
            include_bytes!("viewport.rs").as_slice(),
            include_bytes!("window.rs").as_slice(),
            include_bytes!("../selection.qml").as_slice(),
        ]
        .concat(),
    ));
    fixture_sha
}
