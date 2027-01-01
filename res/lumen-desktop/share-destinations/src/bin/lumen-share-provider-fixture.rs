//! Disposable protocol endpoint used only by the package's behavioral tests.
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    time::Duration,
};
type FixtureResult<T> = Result<T, Box<dyn std::error::Error>>;

fn load_request() -> FixtureResult<(std::ffi::OsString, Value)> {
    let mut args = std::env::args_os();
    let exe = args.next().ok_or("Missing provider executable path")?;
    let action = args.next().ok_or("Missing provider action")?;
    let config = std::path::PathBuf::from(exe).with_extension("json");
    let cfg: Value = serde_json::from_slice(&fs::read(config)?)?;
    Ok((action, cfg))
}

fn main() -> FixtureResult<()> {
    let (action, cfg) = load_request()?;
    let behavior = cfg["behavior"].as_str().unwrap_or("");
    if let Some(path) = cfg["pid"].as_str() {
        fs::write(path, std::process::id().to_string())?;
    }
    if behavior == "descendant" {
        if action == "fixture-child" {
            if let Some(path) = cfg["child"].as_str() {
                fs::write(path, std::process::id().to_string())?;
            }
            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        let executable = std::env::args_os().next().ok_or("Missing provider path")?;
        let _descendant = std::process::Command::new(executable)
            .arg("fixture-child")
            .spawn()?;
        std::thread::sleep(Duration::from_millis(50));
    }
    if matches!(behavior, "hang" | "descendant" | "nonreader") {
        loop {
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    if behavior == "diagnostic" {
        eprintln!("synthetic diagnostic");
        return Ok(());
    }
    if behavior == "flood" {
        let _ = std::io::stdout().write_all(&vec![b'x'; 131072]);
        return Ok(());
    }
    if behavior == "failure" {
        std::process::exit(3)
    }
    serve(&action, &cfg)
}

fn serve(action: &std::ffi::OsStr, cfg: &Value) -> FixtureResult<()> {
    if action == "share-describe" || action == "status" {
        print!(
            "{}",
            cfg["advertisement"]
                .as_str()
                .ok_or("Missing advertisement")?
        );
        return Ok(());
    }
    if action == "share-files" {
        let mut data = vec![];
        std::io::stdin().read_to_end(&mut data)?;
        fs::write(
            cfg["request"].as_str().ok_or("Missing request path")?,
            &data,
        )?;
        println!(
            "{}",
            cfg["outcome"].as_str().unwrap_or(
                &json!({"schema":1,"state":"cancelled","detail":"Synthetic cancellation"})
                    .to_string()
            )
        );
        return Ok(());
    }
    Err("Unexpected provider action".into())
}
