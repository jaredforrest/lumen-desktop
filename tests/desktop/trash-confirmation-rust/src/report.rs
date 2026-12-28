use super::*;
pub(super) fn report(
    fixture: &Fixture,
    options: &Options,
    repo: &Path,
    checks: &[&str],
) -> Result<()> {
    let mut source = BTreeMap::new();
    for relative in [
        "res/lumen-desktop/shell/FilesWindow.qml",
        "res/lumen-desktop/file-jobs/src/lib.rs",
        "res/lumen-desktop/file-jobs/src/trash.rs",
    ] {
        source.insert(relative.to_owned(), sha(&repo.join(relative))?);
    }
    collect_sources(
        repo,
        Path::new("res/lumen-desktop/file-jobs/src"),
        &mut source,
    )?;
    for (name, digest) in provenance::hashes() {
        source.insert(
            format!("tests/desktop/trash-confirmation-rust/src/{name}"),
            digest,
        );
    }
    fs::write(
        fixture.out.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"checks":checks,"final":fixture.state()?,"launcher":options.launcher,"sway":options.sway,"effects":options.effects,"source":source,"isolation":"Disposable HOME/XDG/personal Trash, activation-free private session bus, inert system/audio, only owned Files fragment and private operation service"}),
        )?,
    )?;
    println!("PASS native Trash confirmation, partial outcome and restart");
    Ok(())
}
fn collect_sources(
    repo: &Path,
    folder: &Path,
    source: &mut BTreeMap<String, String>,
) -> Result<()> {
    for row in fs::read_dir(repo.join(folder))? {
        let row = row?;
        let kind = row.file_type()?;
        let path = folder.join(row.file_name());
        if kind.is_dir() {
            collect_sources(repo, &path, source)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            let key = path.to_string_lossy().into_owned();
            if !source.contains_key(&key) {
                source.insert(key, sha(&row.path())?);
            }
        }
    }
    Ok(())
}
