//! Stable process start time and complete credential fields from Linux procfs.
use std::{fs, path::Path};

pub fn identity_fields(root: &Path) -> Result<(u64, Vec<u32>), String> {
    let raw = fs::read_to_string(root.join("stat")).map_err(|error| error.to_string())?;
    let fields = raw
        .rsplit_once(')')
        .ok_or("Invalid process identity")?
        .1
        .split_whitespace()
        .collect::<Vec<_>>();
    if fields.len() < 20 || fields[0] == "Z" {
        return Err("Application process has already exited".into());
    }
    let start = fields[19]
        .parse::<u64>()
        .map_err(|_| "Invalid process identity")?;
    let status = fs::read_to_string(root.join("status")).map_err(|error| error.to_string())?;
    let uids = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .map(|line| {
            line.split_whitespace()
                .map(str::parse)
                .collect::<Result<Vec<u32>, _>>()
        })
        .and_then(Result::ok)
        .unwrap_or_default();
    Ok((start, uids))
}
