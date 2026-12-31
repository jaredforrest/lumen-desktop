use super::interaction::*;
use super::*;
pub(super) fn verify(
    driver: &Driver,
    pointer: &mut Managed,
    opt: &Options,
    template: &Path,
    header_rule: &str,
) -> Result<()> {
    let out = &driver.out;
    let mut checks = Vec::new();
    owner(driver)?;
    checks.push(
        "Installed production settings retains Zoom choice and all existing titlebar alternatives",
    );
    titlebar(driver)?;
    checks.push(
        "Physical Ctrl+F and typed exact visible label select, focus and reveal the exact control",
    );
    zoom(driver, out)?;
    checks.push(
        "Physical titlebar combo choice submits only canonical zoom to synthetic preference owner",
    );
    reduce(driver)?;
    checks
        .push("Down and Enter select the captured second control rather than first category match");
    navigate(driver)?;
    checks.push("Alt+Left restores exact control and focus across categories");
    let con_id = reopen(driver)?;
    checks.push("Close/reopen preserves selected control and usable navigation history");
    unmatched(driver)?;
    checks.push("Unmatched physical search cannot retarget the current page/control");
    hold(driver, pointer, con_id)?;
    checks.push("Held physical result press cannot activate a replacement query result on release");
    click(driver, pointer, con_id)?;
    checks.push("Fresh pointer press/release selects the intended indexed control");
    final_state(driver, out)?;
    effects(out, opt)?;
    save(
        &out.join("result.json"),
        &json!({"passed":true,"checks":checks,"effects":opt.effects,
        "sourceRevision":opt.revision,"fixtureSha256":format!("{:x}", Sha256::digest(include_bytes!("main.rs"))),
            "fixtureSourcesSha256":provenance::hashes(),"templateSha256":digest(template)?,
        "productionHeaderRule":header_rule,"packages":{"launcher":opt.launcher,"compositor":opt.sway,
            "pointer":opt.pointer},
        "scope":"Actual installed owned settings; physical Wayland keyboard/pointer; synthetic preference service; no \
            host writes/provider rows/reference metrics claim"}),
    )?;
    println!("PASS settings search {}", checks.len());
    Ok(())
}
fn final_state(driver: &Driver, out: &Path) -> Result<()> {
    let final_state = driver.state()?;
    ensure(
        final_state["writes"] == 1
            && final_state["windowCalls"] == json!([{"key":"titlebarDoubleClick","value":"zoom"}]),
        "Search/navigation changed another preference",
    )?;
    driver.call(
        env!("LUMEN_SETTINGS_SEARCH_GRIM"),
        &[&path_string(&out.join("final.png"))],
    )?;
    Ok(())
}
fn effects(out: &Path, opt: &Options) -> Result<()> {
    if opt.effects {
        let log = fs::read_to_string(out.join("sway.log"))?;
        for marker in [
            "Creating scenefx FX renderer",
            "GL renderer: llvmpipe",
            "FX RENDERER: Shaders Initialized Successfully",
            "Trying udmabuf allocator",
            "Created GL FBO for buffer",
        ] {
            ensure(
                log.contains(marker),
                format!("Effects renderer marker missing: {marker}"),
            )?;
        }
    }
    Ok(())
}
