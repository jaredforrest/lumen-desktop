use super::*;

pub(super) fn open(t: &mut Test) -> Result<(PathBuf, Vec<u8>, Value, PathBuf)> {
    let document = t.docs.join("document.pdf");
    let bytes = pdf(&document)?;
    t.call("startPreview", &["quick", &s(&document)])?;
    let page = t.wait_state("quick", "rendered PDF reply", |v| {
        v["result"]["type"] == "image"
    })?;
    let page_resource = uri_path(page["result"]["uri"].as_str().ok_or("PDF URI")?);
    ensure(
        s(&page_resource).contains("lumen-preview-snapshots-"),
        "PDF page not snapshotted",
    )?;
    Ok((document, bytes, page, page_resource))
}

pub(super) fn release(t: &mut Test, page_resource: &std::path::Path) -> Result<()> {
    let cache = PathBuf::from(t.f.env.get("XDG_CACHE_HOME").ok_or("cache home")?)
        .join("lumen-desktop/previews");
    if cache.exists() {
        for e in fs::read_dir(cache)? {
            let p = e?.path();
            if p.extension().is_some_and(|v| v == "png") {
                fs::remove_file(p)?
            }
        }
    }
    ensure(
        page_resource.exists(),
        "PDF page did not survive cache prune",
    )?;
    t.call("release", &["quick"])?;
    t.wait_state("quick", "retained PDF page after cache prune", |v| {
        v["imageStatus"] == 1
    })?;
    t.check("Actual PDF raster remains available after shared renderer cache pruning");
    Ok(())
}

pub(super) fn navigate(
    t: &mut Test,
    out: &std::path::Path,
    page: &Value,
    page_resource: PathBuf,
) -> Result<()> {
    let input = PathBuf::from(page["result"]["resourcePath"].as_str().ok_or("PDF input")?);
    let token = page["result"]["sourceToken"].clone();
    let mut uris = vec![page_resource];
    t.focus("Quick Look")?;
    let mut proof = Vec::<Value>::new();
    for number in [2, 3] {
        t.key(&["-k", "Down"])?;
        let v = t.wait_state("quick", &format!("physical PDF page {number}"), |v| {
            v["result"]["requestedPage"] == number && v["imageStatus"] == 1
        })?;
        let raster = uri_path(v["result"]["uri"].as_str().ok_or("page URI")?);
        ensure(
            !uris.contains(&raster) && raster.exists() && input.exists(),
            "PDF paging reused or lost resource",
        )?;
        ensure(
            v["result"]["resourcePath"] == s(&input) && v["result"]["sourceToken"] == token,
            "PDF input/token changed on paging",
        )?;
        wait("previous PDF rasters retired", 20, || {
            Ok(uris.iter().all(|p| !p.exists()).then_some(()))
        })?;
        uris.push(raster);
        proof.push(v)
    }
    fs::write(
        out.join("pdf-leases.json"),
        serde_json::to_vec_pretty(&json!({"input":s(&input),"pages":proof}))?,
    )?;
    t.check("Physical PDF paging reuses exact immutable input and retires previous page rasters without URI reuse");
    Ok(())
}

pub(super) fn replace(t: &mut Test, document: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let replacement = t.docs.join("replacement-document.pdf");
    fs::write(&replacement, bytes)?;
    fs::rename(replacement, document)?;
    t.key(&["-k", "Up"])?;
    t.wait_state("quick", "changed original PDF token refused", |v| {
        v["result"]["error"].as_str().is_some_and(|s| !s.is_empty()) && v["source"] == ""
    })?;
    t.check("Paging after original PDF replacement remains explicitly unavailable rather than adopting a replacement");
    Ok(())
}
