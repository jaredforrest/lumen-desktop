//! Bounded provider status and explicit open/send commands.
use serde_json::{Value, json};
use std::{
    env, fs, io,
    os::{
        fd::AsRawFd,
        unix::{fs::PermissionsExt, process::CommandExt},
    },
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    time::{Duration, Instant},
};

const LIMIT: usize = 16_384;

fn normalize(value: Value) -> Result<Value, String> {
    let available = value
        .get("available")
        .and_then(Value::as_bool)
        .ok_or("Invalid provider status")?;
    let active = value
        .get("active")
        .and_then(Value::as_bool)
        .ok_or("Invalid provider status")?;
    let send = value
        .get("canSend")
        .map(Value::as_bool)
        .unwrap_or(Some(false))
        .ok_or("Invalid provider send capability")?;
    let detail = value
        .get("detail")
        .map(Value::as_str)
        .unwrap_or(Some(""))
        .ok_or("Invalid provider detail")?;
    if detail.chars().count() > 160 || detail.chars().any(char::is_control) {
        return Err("Invalid provider detail".into());
    }
    if (active || send) && !available {
        return Err("Unavailable provider cannot report active or send".into());
    }
    Ok(json!({"available":available,"active":active,"canSend":send,"detail":detail}))
}

fn configured() -> Result<Option<PathBuf>, String> {
    let Some(value) = env::var_os("LUMEN_NEARBY_SHARING_PROVIDER") else {
        return Ok(None);
    };
    if value.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err("Immutable configured provider required".into());
    }
    let resolved = fs::canonicalize(path).map_err(|_| "Immutable configured provider required")?;
    let meta = resolved
        .metadata()
        .map_err(|_| "Immutable configured provider required")?;
    if !resolved.starts_with("/nix/store")
        || !meta.is_file()
        || meta.permissions().mode() & 0o111 == 0
    {
        return Err("Immutable configured provider required".into());
    }
    Ok(Some(resolved))
}

mod provider;
use provider::status;
fn run() -> Result<Option<Value>, String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let action = args.first().and_then(|s| s.to_str()).unwrap_or("");
    let sending = action == "send";
    if sending {
        if !(2..=129).contains(&args.len()) || args[1..].iter().any(|p| !Path::new(p).is_absolute())
        {
            return Err("Expected status, open, or send with absolute local paths".into());
        }
    } else if args.len() != 1 || !matches!(action, "status" | "open") {
        return Err("Expected status, open, or send with absolute local paths".into());
    }
    let provider = configured()?;
    if action == "status" {
        return Ok(Some(match provider {
            Some(path) => status(&path, Duration::from_secs(2))?,
            None => {
                json!({"available":false,"active":false,"canSend":false,"detail":"Not configured"})
            }
        }));
    }
    let provider = provider.ok_or("No nearby sharing provider configured")?;
    if sending
        && !status(&provider, Duration::from_secs(2))?
            .get("canSend")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        return Err("Provider does not currently offer sending".into());
    }
    let error = Command::new(provider).args(&args).exec();
    Err(error.to_string())
}

fn main() -> ExitCode {
    let action = env::args_os().nth(1);
    match run() {
        Ok(Some(result)) => {
            println!("{result}");
            ExitCode::SUCCESS
        }
        Ok(None) => ExitCode::SUCCESS,
        Err(_) if action.as_deref() == Some(std::ffi::OsStr::new("status")) => {
            println!(
                "{}",
                json!({"available":false,"active":false,"canSend":false,"detail":"Unavailable"})
            );
            ExitCode::SUCCESS
        }
        Err(_) => {
            eprintln!("Nearby sharing provider is unavailable");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;
    use serde_json::json;
    #[test]
    fn provider_schema_is_narrow() {
        assert_eq!(
            normalize(json!({"available":true,"active":false,"extra":4})).unwrap(),
            json!({"available":true,"active":false,"canSend":false,"detail":""})
        );
        for value in [
            json!({}),
            json!([]),
            json!({"available":1,"active":false}),
            json!({"available":false,"active":true}),
            json!({"available":false,"active":false,"canSend":true}),
            json!({"available":true,"active":false,"detail":"bad\nline"}),
        ] {
            assert!(normalize(value).is_err());
        }
    }
}
