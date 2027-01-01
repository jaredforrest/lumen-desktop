use super::{Value, json};
use std::{fs, path::Path, process::Command};

pub(super) const EFI_GUID: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";

pub(super) fn command_json(program: &str, args: &[&str]) -> Result<Value, String> {
    let output = Command::new("timeout")
        .arg("4s")
        .arg(program)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!("{program} failed"));
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}

pub(super) fn encrypted(items: &[Value]) -> bool {
    !items.is_empty()
        && items.iter().all(|item| {
            item.get("type").and_then(Value::as_str) == Some("crypt")
                || item
                    .get("children")
                    .and_then(Value::as_array)
                    .is_some_and(|children| encrypted(children))
        })
}

pub(super) fn encryption_status_with(
    mut run: impl FnMut(&str, &[&str]) -> Result<Value, String>,
) -> Value {
    let result = (|| -> Result<bool, String> {
        let mounts = run(
            "findmnt",
            &[
                "--json",
                "--mountpoint",
                "/persist",
                "--output",
                "SOURCE,FSTYPE",
            ],
        )?;
        let source = mounts["filesystems"][0]["source"]
            .as_str()
            .ok_or("No source")?
            .split('[')
            .next()
            .ok_or("No source")?;
        if !source.starts_with("/dev/") {
            return Err("Not a block device".into());
        }
        let devices = run(
            "lsblk",
            &["--json", "--inverse", "--tree", "--output", "TYPE", source],
        )?;
        let paths = devices["blockdevices"]
            .as_array()
            .ok_or("No block devices")?;
        Ok(encrypted(paths))
    })();
    match result {
        Ok(true) => {
            json!({"state":"enabled","value":"Encrypted",
                "detail":"Persistent storage is mounted through an encrypted device. \
                          Other disks and removable drives are separate."})
        }
        Ok(false) => {
            json!({"state":"unknown","value":"Not confirmed",
                "detail":"No active device-encryption layer was found for persistent storage. \
                          Other forms of encryption are not assessed here."})
        }
        Err(_) => json!({"state":"unknown","value":"Unavailable",
                "detail":"The encryption status of persistent storage could not be read."}),
    }
}

fn firmware_flag(directory: &Path, name: &str) -> Result<u8, String> {
    let bytes = fs::read(directory.join(format!("{name}-{EFI_GUID}")))
        .map_err(|error| error.to_string())?;
    if bytes.len() != 5 || bytes[4] > 1 {
        return Err("Invalid firmware flag".into());
    }
    Ok(bytes[4])
}

pub(super) fn secure_boot_status(directory: &Path) -> Value {
    match (
        firmware_flag(directory, "SecureBoot"),
        firmware_flag(directory, "SetupMode"),
    ) {
        (Ok(1), Ok(0)) => json!({"state":"enabled","value":"On",
                "detail":"Firmware reports Secure Boot is enabled for this boot."}),
        (Ok(0), Ok(_)) => json!({"state":"disabled","value":"Off",
                "detail":"Firmware reports Secure Boot is disabled."}),
        _ => {
            json!({"state":"unknown","value":"Unavailable",
                "detail":"Firmware status could not be read. \
                          A configured bootloader alone does not confirm Secure Boot is enabled."})
        }
    }
}
