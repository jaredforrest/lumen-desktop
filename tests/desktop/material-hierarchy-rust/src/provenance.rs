use super::*;
use serde_json::Map;

fn collect(root: &Path, dir: &Path, records: &mut Map<String, Value>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            collect(root, &path, records)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            ensure(
                kind.is_file(),
                format!("Expected regular Rust source {}", path.display()),
            )?;
            records.insert(s(path.strip_prefix(root)?)?.to_owned(), json!(sha(&path)?));
        }
    }
    Ok(())
}

pub(super) fn hashes(root: &Path) -> Result<Map<String, Value>> {
    let mut records = Map::new();
    let scene = "tests/desktop/material_fixture/hierarchy.qml";
    records.insert(scene.to_owned(), json!(sha(&root.join(scene))?));
    for project in ["material-hierarchy-rust", "application-isolation"] {
        let dir = format!("tests/desktop/{project}/src");
        collect(root, &root.join(&dir), &mut records)?;
        ensure(
            records.contains_key(&format!("{dir}/main.rs")),
            format!("Missing entry point in {dir}"),
        )?;
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_nested_sources_and_requires_entry_points() -> Result<()> {
        let root = env::temp_dir().join(format!("lumen-provenance-{}", std::process::id()));
        fs::create_dir(&root)?;
        let desktop = root.join("tests/desktop");
        for project in ["material-hierarchy-rust", "application-isolation"] {
            let src = desktop.join(project).join("src");
            fs::create_dir_all(src.join("checks"))?;
            fs::write(src.join("main.rs"), "entry")?;
            fs::write(src.join("checks/nested.rs"), project)?;
            fs::write(src.join("checks/notes.txt"), "ignored")?;
        }
        fs::create_dir_all(desktop.join("material_fixture"))?;
        fs::write(desktop.join("material_fixture/hierarchy.qml"), "scene")?;
        let records = hashes(&root)?;
        assert_eq!(records.len(), 5);
        assert_eq!(
            records["tests/desktop/application-isolation/src/checks/nested.rs"],
            shabytes(b"application-isolation")
        );
        fs::remove_file(desktop.join("application-isolation/src/main.rs"))?;
        assert!(hashes(&root).is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
