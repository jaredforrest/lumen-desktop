use super::*;

pub(super) fn cancel(
    f: &mut Fixture,
    folder: &std::path::Path,
    collision: &std::path::Path,
    desktop: &std::path::Path,
    peer: &std::path::Path,
) -> Result<()> {
    gesture(f, (desktop, peer), (150, 120), (1180, -60), false)?;
    wait_true("Incoming confirmation", || {
        Ok(state(f, desktop)?["dropPrompt"] == true)
    })?;
    require(
        !folder.join("fresh.txt").exists()
            && fs::read_to_string(folder.join("collision.txt"))? == "existing destination"
            && fs::read_to_string(collision)? == "source collision",
        "Incoming copy before confirmation",
    )?;
    f.screenshot("incoming-confirmation.png", false)?;
    f.key("Escape")?;
    wait_true("Incoming Escape", || {
        Ok(state(f, desktop)?["dropPrompt"] == false)
    })?;
    require(
        !folder.join("fresh.txt").exists(),
        "Escape copied incoming file",
    )?;
    Ok(())
}

pub(super) fn confirm(
    f: &mut Fixture,
    folder: &std::path::Path,
    collision: &std::path::Path,
    fresh: &std::path::Path,
    (desktop, peer): (&std::path::Path, &std::path::Path),
) -> Result<()> {
    pause(700);
    gesture(f, (desktop, peer), (150, 120), (1180, -60), false)?;
    wait_true("Incoming second confirmation", || {
        Ok(state(f, desktop)?["dropPrompt"] == true)
    })?;
    ipc(f, desktop, "confirm")?;
    wait_true("Confirmed incoming copy", || {
        Ok(folder.join("fresh.txt").exists())
    })?;
    require(
        fs::read_to_string(folder.join("fresh.txt"))? == "source fresh"
            && fs::read_to_string(folder.join("collision.txt"))? == "existing destination"
            && fs::read_to_string(fresh)? == "source fresh"
            && fs::read_to_string(collision)? == "source collision"
            && state(f, peer)?["action"] == 1,
        "Confirmed copy changed sources or collision",
    )?;
    Ok(())
}

pub(super) fn background(
    f: &mut Fixture,
    desktop: &std::path::Path,
    peer: &std::path::Path,
) -> Result<()> {
    pause(700);
    gesture(f, (desktop, peer), (150, 120), (1000, 550), false)?;
    f.screenshot("background-drop.png", false)?;
    wait_true("Background incoming confirmation", || {
        Ok(state(f, desktop)?["dropPrompt"] == true)
    })?;
    require(
        !f.desktop.join("fresh.txt").exists(),
        "Background copy before confirmation",
    )?;
    f.key("Escape")?;
    wait_true("Background Escape", || {
        Ok(state(f, desktop)?["dropPrompt"] == false)
    })?;
    require(
        !f.desktop.join("fresh.txt").exists(),
        "Background Escape copied file",
    )?;
    Ok(())
}
