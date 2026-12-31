use super::*;

pub(super) fn drag(options: &Options, fixture: &mut Fixture<'_>, aa: i64, cc: i64) -> Result<()> {
    // Physical divider motion and Escape must preserve the other window.
    let other = fixture.box_rect(cc)?;
    fixture.begin_divider(aa)?;
    fixture.motion(180.0, 0.0)?;
    fixture.button("r")?;
    require(
        fixture.ratio(aa)? > 0.6 && fixture.box_rect(cc)? == other,
        "Physical divider changed wrong window",
    )?;
    let changed = fixture.ratio(aa)?;
    fixture.begin_divider(aa)?;
    fixture.motion(-140.0, 0.0)?;
    call(&options.keyboard, &["-k", "Escape"], &fixture.values)?;
    fixture.button("r")?;
    require(
        (fixture.ratio(aa)? - changed).abs() < 0.01,
        "Escape did not restore ratio",
    )?;
    Ok(())
}

pub(super) fn double_click(fixture: &mut Fixture<'_>, aa: i64) -> Result<()> {
    thread::sleep(Duration::from_millis(350));
    fixture.begin_divider(aa)?;
    fixture.button("r")?;
    fixture.button("p")?;
    fixture.button("r")?;
    require(
        (fixture.ratio(aa)? - 0.5).abs() < 0.01,
        "Stationary double click did not reset divider",
    )?;
    Ok(())
}

pub(super) fn rapid(fixture: &mut Fixture<'_>, aa: i64) -> Result<(f64, f64)> {
    // A rapid drag followed by another press must remain a drag, not a double click.
    let parent = fixture.required_parent(aa)?;
    fixture.at(
        f(&parent["rect"], "x")? + f(&parent["rect"], "width")? * fixture.ratio(aa)?,
        f(&parent["rect"], "y")? + 200.0,
    )?;
    fixture.motion(0.1, 0.0)?;
    thread::sleep(Duration::from_millis(350));
    let started = Instant::now();
    fixture.pointer_burst("p\nm 100 0\nr\np\n")?;
    wait("first rapid divider drag", || {
        Ok((fixture.ratio(aa)? > 0.55).then_some(()))
    })?;
    let after_repress = fixture.ratio(aa)?;
    let elapsed = started.elapsed().as_secs_f64();
    require(
        elapsed < 0.3,
        format!("Rapid pointer burst took {elapsed:.3}s"),
    )?;
    Ok((elapsed, after_repress))
}

pub(super) fn repress(fixture: &mut Fixture<'_>, aa: i64, after_repress: f64) -> Result<f64> {
    fixture.pointer_burst("m 50 0\nr\n")?;
    wait("second rapid divider drag", || {
        Ok((fixture.ratio(aa)? > after_repress + 0.02).then_some(()))
    })?;
    let after_second_drag = fixture.ratio(aa)?;
    let parent = fixture.required_parent(aa)?;
    fixture.at(
        f(&parent["rect"], "x")? + f(&parent["rect"], "width")? * fixture.ratio(aa)?,
        f(&parent["rect"], "y")? + 200.0,
    )?;
    fixture.motion(0.1, 0.0)?;
    thread::sleep(Duration::from_millis(350));
    fixture.pointer_burst("p\nr\np\nr\n")?;
    wait("genuine divider double click", || {
        Ok(((fixture.ratio(aa)? - 0.5).abs() < 0.01).then_some(()))
    })?;
    Ok(after_second_drag)
}

pub(super) fn report(
    fixture: &mut Fixture<'_>,
    x: &Path,
    aa: i64,
    after_repress: f64,
    elapsed: f64,
    after_second_drag: f64,
) -> Result<()> {
    let checks = [
        "physical divider drag",
        "Escape restores ratio",
        "quick drag then press starts another drag instead of resetting",
        "stationary double-click resets division",
    ];
    fs::write(
        x.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"passed":true,"rapid_press_observation_seconds":elapsed,"ratio_after_rapid_repress":after_repress,
                    "ratio_after_second_drag":after_second_drag,"reset_ratio":fixture.ratio(aa)?,"checks":checks}),
        )?,
    )?;
    println!("PASS physical divider movement slop and genuine double-click reset");
    Ok(())
}
