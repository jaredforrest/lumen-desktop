use super::*;
pub(super) fn compatible(f: &mut Harness, target: &Path, seed: &Path) -> Result<(Value, bool)> {
    let local = f.launch_s(
        &target,
        &["--local", "--multiline", "--seed-file", &s(&seed)],
        "legacy-local.log",
    )?;
    focus_app(f, "org.lumen.LocalTarget")?;
    chord(f, "a")?;
    chord(f, "c")?;
    pause(1500);
    focus_viewer(f)?;
    let compatible = paste_until(f, false, LEGACY)?;
    let before_reject = f.safe_target()?;
    save(
        &f.out.join("legacy-compatible-receipt.json"),
        &before_reject,
    )?;
    let raw_latin1 = b"Set CLIPBOARD 'legacy caf\xe9 \xa3\ncompatible\ttext\n'";
    let wire_received = fs::read(f.out.join("legacy-x11vnc.log"))?
        .windows(raw_latin1.len())
        .any(|bytes| bytes == raw_latin1);
    ensure(
        wire_received,
        "Actual legacy server did not receive exact Latin-1 bytes",
    )?;
    ensure(compatible, "Representable legacy clipboard text differs")?;
    f.stop(local)?;
    wait("legacy local document bus release", || {
        Ok(f.target_named("org.lumen.LocalTarget")
            .is_err()
            .then_some(()))
    })?;
    Ok((before_reject, wire_received))
}
