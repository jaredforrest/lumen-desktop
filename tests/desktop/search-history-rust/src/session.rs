use super::*;
#[derive(Default)]
struct Parsed {
    launcher: Option<PathBuf>,
    app_launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer_tool: Option<PathBuf>,
    output: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
pub(super) fn options() -> Result<Options> {
    let mut parsed = Parsed::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--app-launcher") => {
                parsed.app_launcher =
                    Some(PathBuf::from(args.next().ok_or("Missing app launcher")?))
            }
            Some("--sway") => parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--pointer-tool") => {
                parsed.pointer_tool =
                    Some(PathBuf::from(args.next().ok_or("Missing pointer tool")?))
            }
            Some("--output") => {
                parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--effects") => parsed.effects = true,
            Some("--inside") => parsed.inside = true,
            _ => return Err(fail("Unknown search-history fixture option")),
        }
    }
    resolve_options(parsed)
}
fn resolve_options(parsed: Parsed) -> Result<Options> {
    let Parsed {
        launcher,
        app_launcher,
        sway,
        pointer_tool,
        output,
        effects,
        inside,
    } = parsed;
    let output = output.ok_or("--output required")?;
    let output = if output.is_absolute() {
        output
    } else {
        env::current_dir()?.join(output)
    };
    Ok(Options {
        launcher: launcher.ok_or("--launcher required")?,
        app_launcher: app_launcher.ok_or("--app-launcher required")?,
        sway: sway.ok_or("--sway required")?,
        pointer_tool: pointer_tool.ok_or("--pointer-tool required")?,
        output,
        effects,
        inside,
    })
}
pub(super) fn private_session() -> Result<()> {
    owned_session::private_session("lhist", "search-history")
}
