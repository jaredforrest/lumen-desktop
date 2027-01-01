use lumen_native_input_fixtures::{Result, Session, s};
use std::{fs, path::Path};

pub(super) fn start(f: &mut Session, out: &Path, sway: &Path, pointer: &Path) -> Result<usize> {
    let config = out.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x800\nseat seat0 fallback true\nfocus_follows_mouse no\nfor_window [all] \
            floating enable\n",
    )?;
    f.launch(
        &s(sway),
        &["-d", "--unsupported-gpu", "-c", &s(&config)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    f.launch("wtype", &["-s", "60000"], "keyboard.log", false)?;
    let pointer = f.launch(
        &s(pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    f.write(pointer, "m 0 0\n")?;
    Ok(pointer)
}
