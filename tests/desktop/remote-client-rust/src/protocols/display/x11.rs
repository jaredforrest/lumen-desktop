use super::*;
pub(super) fn x11(f: &mut Harness) -> Result<()> {
    let xkb = keymap(f)?;
    f.launch_s(
        f.o.tool("xserver").join("bin/Xvfb"),
        &[
            ":55",
            "-screen",
            "0",
            "1280x720x24",
            "-xkbdir",
            &s(&xkb),
            "-nolisten",
            "unix",
            "-nolisten",
            "local",
            "-listen",
            "tcp",
            "-ac",
        ],
        "xserver.log",
    )?;
    wait("private loopback X server", || {
        Ok(
            TcpStream::connect_timeout(&"127.0.0.1:6055".parse()?, Duration::from_millis(100))
                .ok()
                .map(|_| ()),
        )
    })?;
    f.env.insert("DISPLAY".into(), "127.0.0.1:55".into());
    f.env.insert("GDK_BACKEND".into(), "x11".into());
    Ok(())
}
pub(super) fn keymap(f: &mut Harness) -> Result<PathBuf> {
    fs::create_dir("/bin")?;
    symlink(f.o.tool("posix-shell"), "/bin/sh")?;
    fs::create_dir_all("/share/X11/xkb/compiled")?;
    let xkb = f.out.join("xkb");
    for directory in ["rules", "compiled", "geometry"] {
        fs::create_dir_all(xkb.join(directory))?;
    }
    fs::write(
        xkb.join("geometry/fixture"),
        "default xkb_geometry \"fixture\" {description=\"Private US input fixture\";};\n",
    )?;
    let text = fs::read_to_string("/source/tests/desktop/fixtures/x11-us.xkb")?;
    let sections = [
        ("keycodes", "xkb_keycodes"),
        ("types", "xkb_types"),
        ("compat", "xkb_compatibility"),
        ("symbols", "xkb_symbols"),
    ];
    for (index, (directory, marker)) in sections.iter().enumerate() {
        let start = text.find(marker).ok_or("Keymap section")?;
        let end = if index + 1 < sections.len() {
            start
                + text[start..]
                    .find(sections[index + 1].1)
                    .ok_or("Next keymap section")?
        } else {
            text.rfind("};").ok_or("Keymap end")?
        };
        fs::create_dir(xkb.join(directory))?;
        fs::write(
            xkb.join(directory).join("fixture"),
            format!("default {}\n", text[start..end].trim()),
        )?;
    }
    rules(&xkb)?;
    Ok(xkb)
}
