use super::*;

pub(super) fn samples(t: &mut Test) -> Result<Vec<(PathBuf, &'static str, [u8; 3])>> {
    let colors = [
        ("red", [255, 0, 0]),
        ("green", [0, 128, 0]),
        ("blue", [0, 0, 255]),
        ("yellow", [255, 255, 0]),
        ("magenta", [255, 0, 255]),
    ];
    let mut large = Vec::<(PathBuf, &str, [u8; 3])>::new();
    for (i, (name, rgb)) in colors.iter().enumerate() {
        let path = t.docs.join(format!("working-{i}.bmp"));
        bmp(&path, *rgb)?;
        large.push((path, *name, *rgb))
    }
    let sum = large
        .iter()
        .map(|(p, _, _)| fs::metadata(p).map(|m| m.len()))
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .sum::<u64>();
    ensure(
        sum > 128 * 1024 * 1024,
        "Gallery inputs below lifetime budget",
    )?;
    Ok(large)
}

pub(super) fn show(t: &mut Test, large: &[(PathBuf, &'static str, [u8; 3])]) -> Result<()> {
    t.call("refreshRows", &[])?;
    t.wait_state("files", "large gallery rows", |v| {
        v["ready"] == true
            && large.iter().all(|(p, _, _)| {
                v["rows"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|r| r["path"] == s(p)))
            })
    })?;
    t.call("focusFiles", &[])?;
    let title = t.state("files")?["geometry"]["title"]
        .as_str()
        .ok_or("Files title")?
        .to_owned();
    t.focus(&title)?;
    t.key(&["-M", "ctrl", "-k", "4", "-m", "ctrl"])?;
    t.wait_state("files", "actual Files gallery shortcut", |v| {
        v["viewMode"] == "gallery"
    })?;
    Ok(())
}

pub(super) fn load(
    t: &mut Test,
    surface: &str,
    path: &Path,
    color: &str,
    previous: &mut Vec<PathBuf>,
) -> Result<PathBuf> {
    let accepted = t.state(surface)?["controller"]["accepted"]
        .as_array()
        .ok_or("accepted log")?
        .len();
    t.call("startPreview", &[surface, &s(path)])?;
    let v = t.wait_state(
        surface,
        &format!("{surface} gallery resource {color}"),
        |v| {
            v["result"]["sourcePath"] == s(path)
                && v["result"]["type"] == "image"
                && v["controller"]["accepted"]
                    .as_array()
                    .is_some_and(|a| a.len() > accepted)
        },
    )?;
    let resource = uri_path(v["result"]["uri"].as_str().ok_or("gallery URI")?);
    ensure(
        !previous.contains(&resource) && resource.exists(),
        "Gallery reused URI",
    )?;
    Ok(resource)
}

pub(super) fn decode(
    t: &mut Test,
    surface: &str,
    (color, rgb): (&str, &[u8; 3]),
    previous: &mut Vec<PathBuf>,
    resource: &std::path::Path,
) -> Result<Value> {
    t.call("release", &[surface])?;
    let loaded = t.wait_state(
        surface,
        &format!("{surface} decoded gallery {color}"),
        |v| v["imageStatus"] == 1 && v["source"] == uri(resource),
    )?;
    wait("previous gallery leases retired", 20, || {
        Ok(previous.iter().all(|p| !p.exists()).then_some(()))
    })?;
    previous.push(resource.to_owned());
    ensure(
        bmp_pixel(resource)? == *rgb,
        "Gallery snapshot color changed",
    )?;
    Ok(loaded)
}

pub(super) fn working_set(resource: &std::path::Path) -> Result<u64> {
    let live = fs::read_dir(resource.parent().ok_or("resource parent")?)?
        .filter_map(|e| e.ok().map(|v| v.path()))
        .collect::<Vec<_>>();
    let bytes = live
        .iter()
        .map(|p| fs::metadata(p).map(|m| m.len()))
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .sum::<u64>();
    ensure(
        live.len() == 1 && bytes <= 64 * 1024 * 1024,
        "Gallery working set exceeded bound",
    )?;
    Ok(bytes)
}
