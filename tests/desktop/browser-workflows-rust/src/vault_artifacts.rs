//! Credential-free diagnostics for disposable vault fixtures.
use crate::{Result, fail};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

pub struct ArtifactSecrets {
    values: BTreeSet<String>,
}
impl ArtifactSecrets {
    pub fn new() -> Self {
        Self {
            values: BTreeSet::new(),
        }
    }
    pub fn add(&mut self, value: String) -> Result<String> {
        if value.is_empty() {
            return Err(fail("Nonempty disposable sentinel required"));
        }
        self.values.insert(value.clone());
        Ok(value)
    }
    pub fn redact(&self, text: &str) -> String {
        let mut values = self.values.iter().collect::<Vec<_>>();
        values.sort_by_key(|value| std::cmp::Reverse(value.len()));
        let mut redacted = text.to_owned();
        for value in values {
            redacted = redacted.replace(value.as_str(), "[disposable credential redacted]");
        }
        redacted
    }
    pub fn audit(&self, root: &Path) -> Result<usize> {
        let mut stack = vec![root.to_path_buf()];
        let mut files = 0;
        let mut leaks = false;
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                let info = fs::symlink_metadata(&path)?;
                if info.file_type().is_dir() {
                    stack.push(path);
                    continue;
                }
                if !info.file_type().is_file() || info.len() > 8 * 1024 * 1024 {
                    return Err(fail("Unexpected retained vault artifact"));
                }
                files += 1;
                leaks |= self.redact_file(&path)?;
            }
        }
        if leaks {
            Err(fail(
                "Disposable credential appeared in retained artifacts; removed",
            ))
        } else {
            Ok(files)
        }
    }

    fn redact_file(&self, path: &Path) -> Result<bool> {
        let bytes = fs::read(path)?;
        if bytes
            .windows(b"-----BEGIN ".len())
            .any(|part| part == b"-----BEGIN ")
            && bytes
                .windows(b"PRIVATE KEY-----".len())
                .any(|part| part == b"PRIVATE KEY-----")
        {
            fs::write(path, b"[private key artifact removed]\n")?;
            return Ok(true);
        }
        let mut cleaned = bytes.clone();
        let mut values = self.values.iter().collect::<Vec<_>>();
        values.sort_by_key(|value| std::cmp::Reverse(value.len()));
        for value in values {
            cleaned = replace_bytes(
                &cleaned,
                value.as_bytes(),
                b"[disposable credential redacted]",
            );
        }
        if cleaned != bytes {
            fs::write(path, cleaned)?;
            return Ok(true);
        }
        Ok(false)
    }
}
impl Default for ArtifactSecrets {
    fn default() -> Self {
        Self::new()
    }
}
fn replace_bytes(haystack: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    if needle.is_empty() {
        return haystack.to_vec();
    }
    let mut result = Vec::new();
    let mut start = 0;
    while let Some(offset) = haystack[start..]
        .windows(needle.len())
        .position(|part| part == needle)
    {
        let end = start + offset;
        result.extend_from_slice(&haystack[start..end]);
        result.extend_from_slice(replacement);
        start = end + needle.len();
    }
    result.extend_from_slice(&haystack[start..]);
    result
}
pub fn run_cli(
    program: &Path,
    arguments: &[&str],
    environment: &[(&str, &str)],
    timeout: Duration,
) -> Result<Output> {
    let mut child = Command::new(program)
        .args(arguments)
        .env_clear()
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            child.kill()?;
            let _ = child.wait_with_output();
            return Err(fail("Disposable CLI command exceeded its deadline"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(child.wait_with_output()?)
}

#[cfg(test)]
#[path = "vault_artifacts/tests.rs"]
mod tests;
