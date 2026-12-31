use super::{
    Command, Duration, File, Options, Path, PathBuf, PermissionsExt, Result, Value, choose,
    display, env, focused, fs, geometry, menu, notify, private_copy, prune, region, run, tree,
    unique_file,
};

fn selection(
    mode: &str,
    options: &mut Options,
    window: Option<Value>,
) -> Result<Option<Vec<String>>> {
    let mut command = Vec::new();
    if mode == "Region" {
        let area = if options.geometry.is_some() {
            options.geometry.take()
        } else {
            region()?
        };
        let Some(area) = area else {
            return Ok(None);
        };
        command.extend(["-g".to_owned(), area]);
    } else if mode == "Window" {
        let window = window.ok_or("Focus an application window before capturing it.")?;
        if !["con", "floating_con"].contains(&window["type"].as_str().unwrap_or("")) {
            return Err("Focus an application window before capturing it.".into());
        }
        command.extend(["-g".to_owned(), geometry(&window["rect"])?]);
    } else {
        let name = if options.output.is_some() {
            options.output.take()
        } else {
            display()?
        };
        let Some(name) = name else {
            return Ok(None);
        };
        command.extend(["-o".to_owned(), name]);
    }
    Ok(Some(command))
}

fn recognize(source: &Path) -> Result<()> {
    let cache = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".cache"))
        .join("lumen-desktop/ocr-captures");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    fs::set_permissions(&cache, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let saved = unique_file(&cache, ".png")?;
    if let Err(error) = private_copy(&source, &saved) {
        let _ = fs::remove_file(&saved);
        return Err(error);
    }
    if let Err(error) = run(
        "lumen-desktop-action",
        &[
            "recognize-image",
            saved.to_str().ok_or("Invalid capture path")?,
        ],
    ) {
        let _ = fs::remove_file(&saved);
        return Err(error);
    }
    prune(&cache, 20);
    Ok(())
}

fn save(source: &Path, destination: &Path, action: &str) -> Result<()> {
    let saved = unique_file(&destination, ".png")?;
    if let Err(error) = private_copy(&source, &saved) {
        let _ = fs::remove_file(&saved);
        return Err(error);
    }
    if action == "Save and copy" {
        let file = File::open(&saved).map_err(|e| e.to_string())?;
        let status = Command::new("wl-copy")
            .args(["--type", "image/png"])
            .stdin(file)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("Clipboard rejected the screenshot".into());
        }
    }
    notify(
        "Screenshot saved",
        &saved.to_string_lossy(),
        Some(&saved),
        false,
        None,
    );
    println!("{}", saved.display());
    Ok(())
}

fn deliver(action: &str, source: &Path, destination: &Path) -> Result<()> {
    match action {
        "Recognize text" => recognize(source)?,
        "Copy to clipboard" => {
            let source = File::open(&source).map_err(|e| e.to_string())?;
            let status = Command::new("wl-copy")
                .args(["--type", "image/png"])
                .stdin(source)
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("Clipboard rejected the screenshot".into());
            }
            notify(
                "Screenshot copied",
                "Paste into the destination application.",
                None,
                false,
                None,
            );
        }
        "Preview and annotate" => {
            let saved = unique_file(&destination, ".png")?;
            fs::remove_file(&saved).map_err(|e| e.to_string())?;
            run(
                "satty",
                &[
                    "--filename",
                    source.to_str().ok_or("Invalid capture path")?,
                    "--output-filename",
                    saved.to_str().ok_or("Invalid screenshot path")?,
                ],
            )?;
        }
        _ => save(source, destination, action)?,
    }
    Ok(())
}
pub(super) fn capture(mut options: Options) -> Result<()> {
    // Capture focus before opening any menu.
    let window = focused(&tree()?).cloned();
    let Some(mode) = choose(
        options.mode.as_ref(),
        "Screenshot",
        &["Region", "Window", "Display"],
    )?
    else {
        return Ok(());
    };
    let delay = if let Some(delay) = options.delay {
        delay
    } else {
        let Some(answer) = menu("Delay in seconds", &["0", "3", "5", "10"])? else {
            return Ok(());
        };
        answer.parse::<u32>().map_err(|e| e.to_string())?
    };
    let Some(action) = choose(
        options.action.as_ref(),
        "Output",
        &[
            "Preview and annotate",
            "Save file",
            "Copy to clipboard",
            "Save and copy",
            "Recognize text",
        ],
    )?
    else {
        return Ok(());
    };
    let Some(mut command) = selection(&mode, &mut options, window)? else {
        return Ok(());
    };
    std::thread::sleep(Duration::from_secs_f64((delay as f64).max(0.2)));
    let destination = options.directory.unwrap_or_else(|| {
        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join("data/screenshots")
    });
    let temporary = tempfile::Builder::new()
        .prefix("lumen-capture-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let source = temporary.path().join("capture.png");
    command.push(source.to_string_lossy().into_owned());
    run(
        "grim",
        &command.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    deliver(&action, &source, &destination)
}
