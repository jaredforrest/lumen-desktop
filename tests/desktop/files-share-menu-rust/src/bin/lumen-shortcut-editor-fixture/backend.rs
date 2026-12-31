use super::*;

pub(super) fn provider() -> Result<()> {
    let root = PathBuf::from(env::var("SHORTCUT_FIXTURE_ROOT")?);
    let manifest = load(env::var("SHORTCUT_FIXTURE_MANIFEST")?)?;
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args == ["read"] {
        if fs::read_to_string(root.join("mode"))? == "flood-read" {
            println!("{}", "x".repeat(600 * 1024));
            return Ok(());
        }
        println!("{}", load(root.join("settings.json"))?);
        return Ok(());
    }
    let (value, count) = mutation(&root, &args)?;

    let mode = fs::read_to_string(root.join("mode"))?;
    if mode == "reject" || (mode == "rollback-fail" && count > 0) {
        println!("{}", json!({"error":"Disposable deployment refused"}));
        std::process::exit(1);
    }
    let saved = json!({"shortcuts":value});
    store(root.join("settings.json"), &saved)?;
    publish_mutation(&root, &manifest, &mode, &saved)?;

    if mode == "flood-mutation" {
        println!("{}", "x".repeat(600 * 1024));
        return Ok(());
    }
    if mode == "malformed-mutation" {
        println!("partial deployment response");
        return Ok(());
    }
    println!("{saved}");
    Ok(())
}

fn mutation(root: &std::path::Path, args: &[String]) -> Result<(Value, usize)> {
    require(
        args.len() == 4 && args[0] == "compare-set" && args[1] == "shortcuts",
        "Unexpected settings invocation",
    )?;
    let expected: Value = serde_json::from_str(&args[2])?;
    if load(root.join("settings.json"))?["shortcuts"] != expected {
        println!("{}", json!({"error":"Concurrent settings change"}));
        std::process::exit(1);
    }
    let value: Value = serde_json::from_str(&args[3])?;
    let calls = root.join("calls.jsonl");
    let count = fs::read_to_string(&calls)
        .unwrap_or_default()
        .lines()
        .count();
    writeln!(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&calls)?,
        "{}",
        json!({"section":"shortcuts","value":value})
    )?;
    Ok((value, count))
}

fn publish_mutation(
    root: &std::path::Path,
    manifest: &Value,
    mode: &str,
    saved: &Value,
) -> Result<()> {
    if mode == "publish" || mode == "malformed-mutation" {
        let state = manifest["states"]
            .as_array()
            .ok_or("States")?
            .iter()
            .find(|state| state["settings"] == *saved)
            .ok_or("No actual module generation for request")?;
        publish(&state["bundle"], &root.join("config/lumen-desktop"))?;
        activate(&state["bundle"], root, manifest, &env::vars().collect())?;
    }
    Ok(())
}

pub(super) fn compositor(root: &Path) -> Result<PathBuf> {
    let socket = root.join("runtime/disposable-compositor.sock");
    let listener = UnixListener::bind(&socket)?;
    let root = root.to_owned();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else {
                break;
            };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(500)));
            let mut header = [0u8; 14];
            if stream.read_exact(&mut header).is_err() {
                continue;
            }
            let generation = fs::read_to_string(root.join("live-generation")).unwrap_or_default();
            let witness = load(root.join("manifest.json"))
                .ok()
                .and_then(|v| v["witness"].as_str().map(str::to_owned))
                .unwrap_or_default();
            let mut value = json!({"config":format!("exec_always --no-startup-id {witness} {generation}\n"),
                    "lumen_config_valid":true});
            match fs::read_to_string(root.join("runtime-mode"))
                .unwrap_or_default()
                .as_str()
            {
                "old-provider" => {
                    value.as_object_mut().unwrap().remove("lumen_config_valid");
                }
                "invalid-config" => value["lumen_config_valid"] = json!(false),
                _ => {}
            }
            let reply_type = if u32::from_le_bytes(header[10..].try_into().unwrap()) == 101 {
                let manifest = load(root.join("manifest.json")).unwrap();
                let registry = load(generation.trim()).unwrap();
                let keymap = fs::read_to_string(manifest["keymap"].as_str().unwrap()).unwrap();
                value = json!([{"name":"seat0","lumen_shortcut_layout":{"version":1,"available":true,
                            "name":"English (US)","layout":0,"modifierIndexes":[0,1,2,3,4,5,6,7],"keymap":keymap,
                            "bindings":{"version":1,"bounded":true,"activeMode":"default",
                            "records":native_bindings(&registry).unwrap()}}}]);
                101u32
            } else {
                9u32
            };
            let bytes = value.to_string().into_bytes();
            header[..6].copy_from_slice(b"i3-ipc");
            header[6..10].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
            header[10..].copy_from_slice(&reply_type.to_le_bytes());
            let _ = stream.write_all(&header);
            let _ = stream.write_all(&bytes);
        }
    });
    Ok(socket)
}
