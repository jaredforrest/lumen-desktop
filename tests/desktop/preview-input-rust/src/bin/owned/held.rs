use super::*;

pub(super) fn original(t: &mut Test, kind: &str) -> Result<PathBuf> {
    let target = t.docs.join(if kind == "image" {
        "image.png"
    } else {
        "video.mkv"
    });
    if kind == "image" {
        image(&target, 320, 240, [255, 0, 0])?
    } else {
        fs::remove_file(&target)?;
        video(&t.f, &target, "red", 2)?
    }
    Ok(target)
}

pub(super) fn refresh(t: &mut Test, target: &std::path::Path) -> Result<()> {
    t.call("refreshRows", &[])?;
    t.wait_state("files", "current directory identity", |v| {
        v["ready"] == true
            && v["rows"].as_array().is_some_and(|a| {
                a.iter().any(|r| {
                    r["path"] == s(target)
                        && r["identity"]["inode"].as_str()
                            == fs::metadata(target)
                                .ok()
                                .map(|m| m.ino().to_string())
                                .as_deref()
                })
            })
    })?;
    pause(400);
    Ok(())
}

pub(super) fn begin(
    t: &mut Test,
    surface: &str,
    kind: &str,
    target: &std::path::Path,
) -> Result<(Value, fs::Metadata)> {
    t.call("startPreview", &[surface, &s(target)])?;
    let before = t.wait_state(surface, &format!("{surface} {kind} original reply"), |v| {
        v["result"]["type"] == kind && v["held"] == true
    })?;
    ensure(before["source"] == "", "Held preview had source")?;
    let old = fs::metadata(target)?;
    Ok((before, old))
}

pub(super) fn pause_files(t: &mut Test, surface: &str) -> Result<Option<u32>> {
    let mut paused = None;
    if surface == "files" {
        let children = fs::read_to_string(format!("/proc/{}/task/{}/children", t.shell, t.shell))?;
        let helper = PathBuf::from(t.f.env.get("LUMEN_FILES_BIN").ok_or("Files helper")?)
            .file_name()
            .ok_or("helper name")?
            .to_string_lossy()
            .into_owned();
        let pid = children
            .split_whitespace()
            .filter_map(|v| v.parse::<u32>().ok())
            .find(|pid| {
                fs::read(format!("/proc/{pid}/cmdline"))
                    .is_ok_and(|b| b.windows(helper.len()).any(|v| v == helper.as_bytes()))
            })
            .ok_or("Owned preview Files PID")?;
        let start = stat_start(pid)?;
        let task = Process::pin(pid)?;
        ensure(stat_start(pid)? == start, "Files helper changed")?;
        task.send(libc::SIGSTOP)?;
        t.paused.insert(pid, task);
        paused = Some(pid)
    }
    Ok(paused)
}

pub(super) fn replace(
    t: &mut Test,
    kind: &str,
    target: &std::path::Path,
    old: &fs::Metadata,
) -> Result<fs::Metadata> {
    let replacement = t.docs.join(if kind == "image" {
        "replacement.png"
    } else {
        "replacement.mkv"
    });
    if kind == "image" {
        image(&replacement, 320, 240, [0, 0, 255])?
    } else {
        let _ = fs::remove_file(&replacement);
        video(&t.f, &replacement, "blue", 6)?
    }
    fs::rename(&replacement, target)?;
    let new = fs::metadata(target)?;
    ensure(
        (old.dev(), old.ino()) != (new.dev(), new.ino()),
        "File identity did not change",
    )?;
    Ok(new)
}

pub(super) fn release(t: &mut Test, surface: &str, kind: &str) -> Result<Value> {
    t.call("release", &[surface])?;
    let after = t.wait_state(surface, &format!("{surface} {kind} delayed load"), |v| {
        v["source"].as_str().is_some_and(|s| !s.is_empty())
            && (if kind == "image" {
                v["imageStatus"] == 1
            } else {
                v["duration"].as_i64().unwrap_or(0) > 0
            })
    })?;
    pause(150);
    Ok(after)
}

pub(super) fn sample(
    t: &mut Test,
    surface: &str,
    kind: &str,
    out: &std::path::Path,
    after: &Value,
) -> Result<Value> {
    let screenshot = out.join(format!("{surface}-{kind}.png"));
    t.f.capture(&screenshot, &[])?;
    let mut pixels = Value::Null;
    if kind == "image" {
        let title = after["geometry"]["title"]
            .as_str()
            .ok_or("geometry title")?;
        let node = find_node(&t.f.tree()?, title).ok_or("Preview window")?;
        let g = &after["geometry"];
        let r = &node["rect"];
        let x = r["x"].as_i64().unwrap_or(0) + g["x"].as_i64().unwrap_or(0);
        let y = r["y"].as_i64().unwrap_or(0) + g["y"].as_i64().unwrap_or(0);
        let w = g["width"].as_i64().ok_or("preview width")?;
        let h = g["height"].as_i64().ok_or("preview height")?;
        let crop = Raster::read(&screenshot)?.crop(x + 8, y + 8, x + w - 8, y + h - 42);
        let mut red = 0;
        let mut blue = 0;
        for p in crop.pixels.chunks_exact(3) {
            if p[0] > 200 && p[1] < 40 && p[2] < 40 {
                red += 1
            }
            if p[2] > 200 && p[0] < 40 && p[1] < 40 {
                blue += 1
            }
        }
        pixels = json!({"red":red,"blue":blue})
    }
    Ok(pixels)
}

pub(super) fn verify_replacements(t: &mut Test, out: &std::path::Path) -> Result<()> {
    fs::write(
        out.join("baseline.json"),
        serde_json::to_vec_pretty(&t.results)?,
    )?;
    for result in &t.results {
        if result["kind"] == "image" {
            ensure(
                result["pixels"]["blue"].as_i64().unwrap_or(0)
                    <= result["pixels"]["red"].as_i64().unwrap_or(0),
                "Owned preview reopened blue replacement image",
            )?
        } else {
            let duration = result["after"]["duration"].as_i64().unwrap_or(0);
            let expected = result["before"]["result"]["duration"].as_i64().unwrap_or(0) * 1000;
            ensure(
                (duration - expected).abs() <= 200,
                "Owned preview reopened six-second replacement media",
            )?
        }
    }
    t.check("Files and Quick Look image pixels retain original red after delayed load of replaced blue path");
    t.check(
        "Files and Quick Look actual media decoder retains original two-second resource after six-second replacement");
    Ok(())
}
