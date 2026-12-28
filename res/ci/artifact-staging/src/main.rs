use std::{
    collections::BTreeSet,
    env,
    ffi::{CString, OsStr, OsString},
    fs,
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
        },
    },
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Clone, Copy)]
struct Limits {
    files: usize,
    bytes: u64,
    entries: usize,
    depth: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            files: 100_000,
            bytes: 2 * 1024 * 1024 * 1024,
            entries: 200_000,
            depth: 128,
        }
    }
}
#[derive(Debug, Default)]
struct Report {
    files: usize,
    bytes: u64,
    entries: usize,
    metadata_bytes: u64,
    skipped: Vec<String>,
}
fn patterns(input: &str) -> Result<Vec<&str>> {
    let mut result = BTreeSet::new();
    for line in input.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let name = line
            .strip_prefix("artifacts/")
            .ok_or("Artifact pattern must start with artifacts/")?;
        let plain = name.strip_suffix('*').unwrap_or(name);
        if plain.is_empty()
            || plain == "."
            || plain == ".."
            || plain.contains(['/', '\\', '*', '?', '[', ']'])
        {
            return Err(format!("Unsupported artifact pattern: {line:?}").into());
        }
        result.insert(name);
    }
    if result.is_empty() {
        return Err("Empty artifact include policy".into());
    }
    Ok(result.into_iter().collect())
}
fn matches(name: &[u8], pattern: &str) -> bool {
    pattern.strip_suffix('*').map_or_else(
        || name == pattern.as_bytes(),
        |prefix| name.starts_with(prefix.as_bytes()),
    )
}
mod snapshot;
mod traversal;
use snapshot::stage;
fn destination_parent(root: &Path, output: &Path) -> Result<(PathBuf, PathBuf)> {
    if output
        .components()
        .any(|part| part == std::path::Component::ParentDir)
    {
        return Err("Artifact output cannot contain parent traversal".into());
    }
    let output = if output.is_absolute() {
        output.to_path_buf()
    } else {
        env::current_dir()?.join(output)
    };
    let mut ancestor = output.parent().ok_or("Output has no parent")?.to_path_buf();
    let mut missing = Vec::new();
    loop {
        match fs::symlink_metadata(&ancestor) {
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                missing.push(
                    ancestor
                        .file_name()
                        .ok_or("Output ancestor has no name")?
                        .to_owned(),
                );
                ancestor = ancestor
                    .parent()
                    .ok_or("Output ancestor missing")?
                    .to_path_buf();
            }
            Err(error) => return Err(error.into()),
        }
    }
    let mut parent = ancestor.canonicalize()?;
    if !parent.is_dir() {
        return Err("Output ancestor is not a directory".into());
    }
    for part in missing.into_iter().rev() {
        parent.push(part);
    }
    let destination = parent.join(output.file_name().ok_or("Output has no name")?);
    if destination.starts_with(root.join("artifacts")) {
        return Err("Output must be outside the original artifacts tree".into());
    }
    Ok((parent, destination))
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err("Usage: lumen-stage-artifacts REPOSITORY INCLUDE_FILE OUTPUT".into());
    }
    let report = stage(
        Path::new(&args[0]),
        &fs::read_to_string(&args[1])?,
        Path::new(&args[2]),
        Limits::default(),
    )?;
    println!(
        "Staged {} regular files ({} bytes); {} special entries recorded without dereferencing",
        report.files,
        report.bytes,
        report.skipped.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests;
