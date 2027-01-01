pub mod control;
pub mod corpus;
pub mod dialogs;
pub mod formats;
pub mod keyboard;
pub mod live;
pub mod pdf_viewer;
pub mod rasters;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn error(message: impl Into<String>) -> Box<dyn std::error::Error> {
    message.into().into()
}
pub fn ensure(condition: bool, message: impl Into<String>) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(error(message))
    }
}

/// Hash every Rust module, including scenario helpers, for installed fixture reports.
pub fn fixture_sources() -> Result<std::collections::BTreeMap<String, String>> {
    let root = std::path::Path::new("/source");
    let mut directories = vec![
        root.join("tests/desktop/office-workflows-rust/src"),
        root.join("tests/desktop/application-isolation/src"),
    ];
    let mut sources = std::collections::BTreeMap::new();
    let keyboard = "tests/desktop/browser-workflows-rust/src/keyboard/transport.rs";
    sources.insert(keyboard.to_owned(), formats::digest(&root.join(keyboard))?);
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() {
                directories.push(path);
                continue;
            }
            if kind.is_file() && path.extension() == Some(std::ffi::OsStr::new("rs")) {
                sources.insert(
                    path.strip_prefix(root)?.display().to_string(),
                    formats::digest(&path)?,
                );
            }
        }
    }
    ensure(
        sources.contains_key("tests/desktop/application-isolation/src/main.rs"),
        "Missing application isolation entry point",
    )?;
    for module in [
        "bin/office-native-workflows.rs",
        "control.rs",
        "corpus.rs",
        "formats.rs",
        "live.rs",
        "keyboard.rs",
        "bin/office-native-workflows/atspi.rs",
        "bin/office-native-workflows/history.rs",
        "bin/office-native-workflows/provider_history.rs",
    ] {
        let relative = format!("tests/desktop/office-workflows-rust/src/{module}");
        ensure(
            sources.contains_key(&relative),
            format!("Missing fixture module {relative}"),
        )?;
    }
    Ok(sources)
}

pub fn real_uid() -> libc::uid_t {
    // SAFETY: getuid reads the real user ID without pointers or mutable input.
    unsafe { libc::getuid() }
}

pub fn real_gid() -> libc::gid_t {
    // SAFETY: getgid takes no arguments and returns the real group ID by value.
    unsafe { libc::getgid() }
}
