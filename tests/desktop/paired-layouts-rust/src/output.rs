use super::*;

pub(super) fn remove(fixture: &mut Fixture<'_>, aa: i64, cc: i64) -> Result<()> {
    documented_negatives::relationships(fixture, aa)?;
    fixture.yes(&format!("lumen_pair create {aa} {cc}"))?;
    fixture.yes("output HEADLESS-1 disable")?;
    require(
        fixture.full_parent(aa)?.is_some() && fixture.full_parent(cc)?.is_some(),
        "Output loss broke pair parent",
    )?;
    require(
        i(&fixture.box_rect(aa)?, "x")? >= 1280 && i(&fixture.box_rect(cc)?, "x")? >= 1280,
        "Output loss left pair on disabled output",
    )?;
    Ok(())
}

pub(super) fn leave(fixture: &mut Fixture<'_>, aa: i64, cc: i64) -> Result<()> {
    fixture.yes(&format!("lumen_pair leave {aa}"))?;
    require(
        fixture.required(cc)?["fullscreen_mode"] == 1,
        "Output loss did not preserve survivor",
    )?;
    fixture.yes(&format!("lumen_pair leave {cc}"))?;
    Ok(())
}

pub(super) fn verify(fixture: &mut Fixture<'_>, aa: i64, cc: i64) -> Result<()> {
    for cid in [aa, cc] {
        let rect = fixture.box_rect(cid)?;
        require(
            i(&rect, "x")? >= 1280
                && i(&rect, "x")? < 2280
                && i(&rect, "x")? + i(&rect, "width")? <= 2280
                && i(&rect, "y")? >= 0
                && i(&rect, "y")? + i(&rect, "height")? <= 800,
            format!("Restored window is unreachable after output loss: {rect}"),
        )?;
    }
    Ok(())
}

pub(super) fn capability(fixture: &mut Fixture<'_>) -> Result<()> {
    require(
        fixture.query("get_version")?["native_paired_layouts"] == true,
        "Paired capability disappeared",
    )?;
    Ok(())
}

pub(super) fn ordinary(fixture: &mut Fixture<'_>) -> Result<(i64, Value, Value, String)> {
    fixture.launch_foot("pair-minimize-positive")?;
    let ordinary = id(&fixture
        .app("pair-minimize-positive")?
        .ok_or("Ordinary minimize client missing")?)?;
    fixture.yes(
        &format!(
            "[con_id={ordinary}] floating enable, resize set 360 px 300 px, move absolute position 1400 px 100 px"))?;
    let ordinary_before = fixture.required(ordinary)?;
    let ordinary_box = fixture.box_rect(ordinary)?;
    let ordinary_workspace = fixture.workspace(ordinary)?;
    require(
        ordinary_before["lumen_pair"]["id"].is_null()
            && ordinary_before["lumen_state"]["minimised"] == false,
        "Positive minimize subject is not an ordinary available window",
    )?;
    Ok((ordinary, ordinary_before, ordinary_box, ordinary_workspace))
}

pub(super) fn minimize(
    fixture: &mut Fixture<'_>,
    ordinary: i64,
    ordinary_before: &Value,
    ordinary_box: &Value,
    ordinary_workspace: &str,
) -> Result<(Value, Value)> {
    fixture.yes(&format!("[con_id={ordinary}] lumen_window minimize"))?;
    let ordinary_minimized = fixture.required(ordinary)?;
    require(
        ordinary_minimized["lumen_state"]["minimised"] == true
            && fixture.workspace(ordinary)? == "__i3_scratch",
        "Ordinary minimize did not actually minimize the window",
    )?;
    fixture.yes(&format!("[con_id={ordinary}] scratchpad show"))?;
    let ordinary_restored = fixture.required(ordinary)?;
    require(
        ordinary_restored["pid"] == ordinary_before["pid"]
            && ordinary_restored["lumen_state"]["minimised"] == false
            && ordinary_restored["lumen_state"]["restore_workspace"].is_null()
            && fixture.box_rect(ordinary)? == *ordinary_box
            && fixture.workspace(ordinary)? == *ordinary_workspace,
        "Ordinary minimize restore lost identity or original placement",
    )?;
    Ok((ordinary_minimized, ordinary_restored))
}

pub(super) fn save(
    x: &Path,
    ordinary: i64,
    ordinary_before: &Value,
    ordinary_minimized: &Value,
    ordinary_restored: &Value,
) -> Result<()> {
    fs::write(
        x.join("ordinary-minimize-positive.json"),
        serde_json::to_vec_pretty(
            &json!({"id":ordinary,"before":ordinary_before,"minimized":ordinary_minimized,
                    "restored":ordinary_restored}),
        )?,
    )?;
    Ok(())
}

pub(super) fn check_log(x: &Path) -> Result<()> {
    let log = fs::read_to_string(x.join("sway.log"))?;
    require(
        ![
            "Assertion",
            "Segmentation fault",
            "Expected a fullscreen container",
        ]
        .iter()
        .any(|word| log.contains(word)),
        "Compositor asserted during pair lifecycle",
    )?;
    Ok(())
}

pub(super) fn report(
    options: &Options,
    x: &Path,
    ids: &[i64; 3],
    original: &BTreeMap<i64, Value>,
) -> Result<()> {
    let checks = [
        "dedicated shared full-output space",
        "physical divider drag",
        "Escape restores ratio",
        "double-click reset",
        "swap exact identities",
        "replace restores old partner",
        "exit leaves full-screen survivor",
        "survivor exit restores original",
        "partner close during divider",
        "external partner removal",
        "fixed size and stale IDs reject",
        "bounded client limits constrain physical and command ratios",
        "group reveal and child activation preserve pair",
        "hidden pair management normalizes group before actions",
        "paired minimize rejects with full native state unchanged while ordinary minimize and restore remain \
            functional",
        "nonfinite and out-of-open-interval ratios reject without native state changes",
        "survivor minimize rejects without native state changes",
        "unrelated no-focus window maps outside the pair without stealing focus",
        "actual reparent updates captured owner and modal-only windows reject primary pairing",
        "full-screen source exits to ordinary saved geometry",
        "hide exits without stranding restore state",
        "new app routes outside pair",
        "protocol transient remains visible and focused",
        "transient follows leave replace external move and owner close",
        "explicit parent removal clears captured dialog owner",
        "output loss preserves reachability",
    ];
    fs::write(
        x.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"ids":ids,"original":original,"checks":checks,"effects":options.effects}),
        )?,
    )?;
    println!("PASS native paired placement, divider, identity, exit and output loss");
    Ok(())
}
