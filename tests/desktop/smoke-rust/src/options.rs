use super::*;
pub(super) fn options() -> Result<Options> {
    let mut result = Options {
        theme: "light".into(),
        launcher: "lumen-desktop-shell".into(),
        sway: "sway".into(),
        ..Default::default()
    };
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let text = arg.to_str().ok_or("Non-UTF8 argument")?;
        match text {
            _ => apply(&mut result, text, &mut args)?,
        }
    }
    require(!result.output.as_os_str().is_empty(), "--output required")?;
    require(
        !result.hardware_renderer || (result.window_visuals && result.effects),
        "Hardware rendering is limited to the explicit effects window-visual capture",
    )?;
    require(
        !result.verify_window_hover || result.window_visuals,
        "Hover verification requires window visuals",
    )?;
    require(
        result.corner_reference.is_none() || result.window_visuals,
        "Corner comparison requires window visuals",
    )?;
    require(
        ["light", "dark"].contains(&result.theme.as_str()),
        "--theme must be light or dark",
    )?;
    result.output = if result.output.is_absolute() {
        result.output
    } else {
        env::current_dir()?.join(result.output)
    };
    Ok(result)
}
pub(super) fn apply(
    result: &mut Options,
    text: &str,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<()> {
    match text {
        "--effects" => result.effects = true,
        "--desktop-widgets" => result.desktop_widgets = true,
        "--menu-only" => result.menu_only = true,
        "--window-visuals" => result.window_visuals = true,
        "--hardware-renderer" => result.hardware_renderer = true,
        "--verify-window-hover" => result.verify_window_hover = true,
        "--corner-reference" => {
            result.corner_reference = Some(PathBuf::from(
                args.next()
                    .ok_or("--corner-reference needs capture directory")?,
            ))
        }
        "--theme" => {
            result.theme = args
                .next()
                .ok_or("--theme needs value")?
                .to_string_lossy()
                .into()
        }
        "--inside" => result.inside = true,
        _ => return path(result, text, args),
    }
    Ok(())
}
fn path(result: &mut Options, text: &str, args: &mut impl Iterator<Item = OsString>) -> Result<()> {
    match text {
        "--output" => result.output = PathBuf::from(args.next().ok_or("--output needs path")?),
        "--launcher" => {
            result.launcher = PathBuf::from(args.next().ok_or("--launcher needs path")?)
        }
        "--sway" => result.sway = PathBuf::from(args.next().ok_or("--sway needs path")?),
        "--assets" => {
            result.assets = Some(PathBuf::from(args.next().ok_or("--assets needs path")?))
        }
        "--click-pointer" => {
            result.click_pointer = Some(PathBuf::from(
                args.next().ok_or("--click-pointer needs path")?,
            ))
        }
        "--drag-pointer" => {
            result.drag_pointer = Some(PathBuf::from(
                args.next().ok_or("--drag-pointer needs path")?,
            ))
        }
        _ => return Err(fail(format!("Unknown option: {text}"))),
    }
    Ok(())
}
