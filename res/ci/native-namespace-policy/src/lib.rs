//! Temporary, exact-executable user namespace policy for disposable hosted CI.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const PARAMETERS: [&str; 4] = [
    "kernel/apparmor_restrict_unprivileged_userns",
    "kernel/apparmor_restrict_unprivileged_unconfined",
    "kernel/unprivileged_userns_clone",
    "user/max_user_namespaces",
];

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn hosted(
    environment: &BTreeMap<String, String>,
    release: &BTreeMap<String, String>,
) -> Result<(), String> {
    for (name, expected) in [
        ("GITHUB_ACTIONS", "true"),
        ("RUNNER_ENVIRONMENT", "github-hosted"),
        ("RUNNER_OS", "Linux"),
    ] {
        if environment.get(name).map(String::as_str) != Some(expected) {
            return Err("Only disposable GitHub-hosted Linux jobs may prepare this policy".into());
        }
    }
    if release.get("ID").map(String::as_str) != Some("ubuntu")
        || release.get("VERSION_ID").map(String::as_str) != Some("24.04")
    {
        return Err("Revalidate policy for this runner distribution".into());
    }
    Ok(())
}

pub fn profile_for(executable: &str) -> Result<(String, String), String> {
    let rest = executable
        .strip_prefix("/nix/store/")
        .ok_or("Exact immutable Nix unshare required")?;
    let (hash, version) = rest
        .split_once("-util-linux-")
        .and_then(|(hash, rest)| {
            rest.strip_suffix("/bin/unshare")
                .map(|version| (hash, version))
        })
        .or_else(|| {
            rest.split_once("-bubblewrap-").and_then(|(hash, rest)| {
                rest.strip_suffix("/bin/bwrap")
                    .map(|version| (hash, version))
            })
        })
        .ok_or("Exact immutable namespace executable required")?;
    if hash.len() != 32
        || !hash
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        || version.is_empty()
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.+-".contains(&byte))
    {
        return Err("Exact immutable Nix unshare required".into());
    }
    let name = format!(
        "lumen-native-tests-{}",
        &digest(executable.as_bytes())[..16]
    );
    let text = format!(
        "abi <abi/4.0>,\nprofile {name} \"{executable}\" flags=(unconfined) {{\n  userns,\n}}\n"
    );
    Ok((name, text))
}

pub fn parameters(root: &Path) -> Result<BTreeMap<String, Option<String>>, String> {
    PARAMETERS
        .into_iter()
        .map(|name| {
            let value = match fs::read_to_string(root.join(name)) {
                Ok(text) => Some(text.trim().to_owned()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.to_string()),
            };
            Ok((name.to_owned(), value))
        })
        .collect()
}

mod parser;
mod profile;
mod records;
mod runner;
pub use parser::{ProcessResult, execute_with, loaded_from_output};
pub use records::save_record_with;
pub use runner::run;
pub fn cleanup_policy<P, A>(
    name: &str,
    text: &str,
    attempted: bool,
    mut present: P,
    mut apply: A,
) -> Result<(), String>
where
    P: FnMut(&str) -> Result<bool, String>,
    A: FnMut(&str, &str) -> Result<(), String>,
{
    if !attempted {
        return Ok(());
    }
    if present(name)? {
        apply("--remove", text)?;
    }
    if present(name)? {
        return Err("Test profile remains loaded after cleanup".into());
    }
    Ok(())
}

fn release() -> Result<BTreeMap<String, String>, String> {
    let text = fs::read_to_string("/etc/os-release").map_err(|error| error.to_string())?;
    Ok(text
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.trim_matches('"').to_owned()))
        .collect())
}

fn out_path(value: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(value);
    let path = if path.is_absolute() {
        path
    } else {
        env::current_dir()
            .map_err(|error| error.to_string())?
            .join(path)
    };
    if fs::symlink_metadata(&path).is_ok_and(|info| info.file_type().is_symlink()) {
        return Err("Policy artifacts cannot be symlinks".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests;
