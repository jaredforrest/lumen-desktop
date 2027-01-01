use super::*;

const TRACKED_SOURCES: &[&str] = &[
    "res/lumen-desktop/shell/FilesWindow.qml",
    "res/lumen-desktop/shell/FilesWindowBase.qml",
    "res/lumen-desktop/shell/FilesNetworkPopup.qml",
    "res/lumen-desktop/shell/FilesEditorPopup.qml",
    "res/lumen-desktop/shell/FilesPreviewPane.qml",
    "res/lumen-desktop/shell/FilesErrorDetails.qml",
    "res/lumen-desktop/shell/FilesTagsEditor.qml",
    "res/lumen-desktop/shell/FilesListHeadings.qml",
    "res/lumen-desktop/shell/FilesTransport.qml",
    "res/lumen-desktop/shell/FilesWindowActions.qml",
    "res/lumen-desktop/shell/FilesWindowFrame.qml",
    "res/lumen-desktop/shell/FilesContent.qml",
    "res/lumen-desktop/shell/FilesDialogs.qml",
    "res/lumen-desktop/shell/FilesToolbar.qml",
    "res/lumen-desktop/shell/FilesViews.qml",
    "res/lumen-desktop/shell/FilesState.qml",
    "res/lumen-desktop/shell/FilesDropArea.qml",
    "res/lumen-desktop/shell/FilesBandSelection.qml",
    "res/lumen-desktop/shell/FilesInstance.qml",
    "res/lumen-desktop/shell/ColumnView.qml",
    "res/lumen-desktop/shell/DocumentTabs.qml",
    "res/lumen-desktop/shell/TrashActionsState.qml",
    "res/lumen-desktop/shell/TrashConfirmation.qml",
    "res/lumen-desktop/shell/TrashResults.qml",
    "res/lumen-desktop/shell/FilesShortcuts.js",
    "res/lumen-desktop/shell/FilesReplies.js",
    "res/lumen-desktop/shell/FilesHistoryModel.js",
    "res/lumen-desktop/shell/FilesSelectionModel.js",
    "res/lumen-desktop/shell/FilesTabModel.js",
    "res/lumen-desktop/file-jobs/src/lib.rs",
    "res/lumen-desktop/file-jobs/src/trash.rs",
];

pub(super) fn report(
    fixture: &Fixture,
    options: &Options,
    repo: &Path,
    checks: &[&str],
) -> Result<()> {
    let mut source = BTreeMap::new();
    for &relative in TRACKED_SOURCES {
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
            &json!({"passed":true,"checks":checks,"final":fixture.state()?,"launcher":options.launcher,
                "sway":options.sway,"effects":options.effects,"source":source,"isolation":"Disposable HOME/XDG/\
                personal Trash, activation-free private session bus, inert system/audio, only owned Files \
                fragment and private operation service"}),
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
