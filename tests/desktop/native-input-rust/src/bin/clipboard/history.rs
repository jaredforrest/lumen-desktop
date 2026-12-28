use super::*;

pub(super) fn restart(c: &mut Fixture) -> Result<()> {
    clear(c)?;
    c.stop()?;
    c.start()?;
    pause(500);
    c.refresh("")?;
    ensure(
        empty(c)?,
        "Clear and watcher restart replayed retired offer",
    )?;
    c.producer("Synthetic alpha", None, 0)?;
    wait("same-byte new offer", 12, || {
        Ok(has(c, "Synthetic alpha")?.then_some(()))
    })?;
    Ok(())
}

pub(super) fn captured_copy(c: &mut Fixture, alpha_id: &str) -> Result<()> {
    clear(c)?;
    c.stop()?;
    c.f.call("wl-copy", &["--clear"])?;
    c.start()?;
    pause(200);
    c.producer("Synthetic first after empty", None, 0)?;
    wait("first after empty", 12, || {
        Ok(has(c, "Synthetic first after empty")?.then_some(()))
    })?;
    c.ipc("capturedCopy", &[&format!("clipboard:{alpha_id}:")])?;
    pause(150);
    ensure(
        c.paste()? == "Synthetic first after empty",
        "Retired identity copied replacement row",
    )?;
    Ok(())
}

pub(super) fn html(c: &mut Fixture) -> Result<()> {
    clear(c)?;
    c.producer("@html-first", None, 0)?;
    wait("plaintext preferred", 12, || {
        Ok(has(c, "Synthetic plain preferred")?.then_some(()))
    })?;
    ensure(
        !c.history()?["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["text"].as_str().unwrap_or("").contains("<b>")),
        "HTML displaced plaintext",
    )?;
    clear(c)?;
    c.producer("@html-only", None, 0)?;
    pause(250);
    ensure(empty(c)?, "Rich-only offer treated as text")?;
    Ok(())
}

pub(super) fn markers(c: &mut Fixture) -> Result<()> {
    for marker in ["x-kde-passwordManagerHint", "application/x-keepassxc"] {
        c.producer(&format!("Synthetic excluded {marker}"), Some(marker), 0)?;
        pause(200);
        let replacement = format!("Synthetic replacement {marker}");
        c.producer(&replacement, None, 0)?;
        wait("sensitive marker replacement", 12, || {
            Ok(has(c, &replacement)?.then_some(()))
        })?;
        c.refresh("")?;
        ensure(
            !c.history()?["entries"].as_array().unwrap().iter().any(|v| {
                v["text"]
                    .as_str()
                    .unwrap_or("")
                    .contains("Synthetic excluded")
            }),
            "Sensitive MIME offer retained",
        )?;
    }
    Ok(())
}

pub(super) fn pending(c: &mut Fixture) -> Result<()> {
    let pending_before_clear = c.producer("Synthetic pending before clear", None, 1000)?;
    wait("pending transfer", 12, || {
        Ok(fs::read_to_string(&pending_before_clear)?
            .contains("send text/")
            .then_some(()))
    })?;
    clear(c)?;
    pause(1100);
    ensure(empty(c)?, "In-flight pre-clear offer repopulated history")?;
    Ok(())
}

pub(super) fn replacement(c: &mut Fixture) -> Result<()> {
    let delayed = c.producer("Synthetic delayed retired", None, 500)?;
    wait("delayed transfer", 12, || {
        Ok(fs::read_to_string(&delayed)?
            .contains("send text/")
            .then_some(()))
    })?;
    c.producer("Synthetic replacement after pending", None, 0)?;
    wait("replacement after pending", 12, || {
        Ok(has(c, "Synthetic replacement after pending")?.then_some(()))
    })?;
    pause(550);
    ensure(
        !has(c, "Synthetic delayed retired")?,
        "Retired delayed offer was retained",
    )?;
    Ok(())
}

pub(super) fn oversize(c: &mut Fixture) -> Result<()> {
    c.producer("@oversize", None, 0)?;
    pause(250);
    ensure(
        !c.history()?["entries"].as_array().unwrap().iter().any(|v| {
            let text = v["text"].as_str().unwrap_or("");
            text.len() > 4096 || text.starts_with("XXX")
        }),
        "Oversize offer retained",
    )?;
    Ok(())
}

pub(super) fn timeout(c: &mut Fixture) -> Result<()> {
    let slow = c.producer("Synthetic timed out", None, 3500)?;
    wait("slow transfer", 12, || {
        Ok(fs::read_to_string(&slow)?
            .contains("send text/")
            .then_some(()))
    })?;
    pause(3200);
    ensure(!has(c, "Synthetic timed out")?, "Timed-out offer retained")?;
    c.producer("Synthetic allowed after markers", None, 0)?;
    wait("allowed after markers", 12, || {
        Ok(has(c, "Synthetic allowed after markers")?.then_some(()))
    })?;
    Ok(())
}
