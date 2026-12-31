use super::{Args, PathBuf, env};
pub(super) fn arguments() -> Result<Args, String> {
    let mut parsed = Args::default();
    let mut items = env::args().skip(1);
    while let Some(arg) = items.next() {
        match arg.as_str() {
            "--mode" => parsed.mode = Some(items.next().ok_or("--mode requires a value")?),
            "--at" => parsed.at = Some(items.next().ok_or("--at requires a value")?),
            "--state-dir" => {
                parsed.state_dir = Some(PathBuf::from(
                    items.next().ok_or("--state-dir requires a path")?,
                ))
            }
            "--print" => parsed.print_only = true,
            "--no-desktop" => parsed.no_desktop = true,
            "--settings" => parsed.settings = true,

            _ => set_argument(&mut parsed, &arg, &mut items)?,
        }
    }
    if parsed
        .mode
        .as_deref()
        .is_some_and(|mode| !["auto", "light", "dark", "black"].contains(&mode))
    {
        return Err("Unsupported appearance mode".into());
    }
    Ok(parsed)
}

fn set_argument(
    parsed: &mut Args,
    arg: &str,
    items: &mut impl Iterator<Item = String>,
) -> Result<(), String> {
    let field = match arg {
        "--set" => &mut parsed.set,
        "--set-search" => &mut parsed.set_search,
        "--set-notifications" => &mut parsed.set_notifications,
        "--set-control-centre" => &mut parsed.set_control_centre,
        "--set-windows" => &mut parsed.set_windows,
        "--set-desktop" => &mut parsed.set_desktop,
        "--set-menu-bar" => &mut parsed.set_menu_bar,
        _ => return Err(format!("Unknown option: {arg}")),
    };
    let key = items
        .next()
        .ok_or_else(|| format!("{arg} requires a key"))?;
    let value = items.next().ok_or_else(|| format!("{arg} requires JSON"))?;
    *field = Some((key, value));
    Ok(())
}

impl Args {
    pub(super) fn editing(&self) -> bool {
        self.set.is_some()
            || self.set_search.is_some()
            || self.set_notifications.is_some()
            || self.set_control_centre.is_some()
            || self.set_windows.is_some()
            || self.set_desktop.is_some()
            || self.set_menu_bar.is_some()
    }
}
