use super::*;

#[derive(Default)]
struct Parsed {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer_tool: Option<PathBuf>,
    output: Option<PathBuf>,
    assets: Option<PathBuf>,
    inside: bool,
}
pub(super) fn options(unknown: &'static str) -> Result<Options> {
    let mut parsed = Parsed::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--pointer-tool") => {
                parsed.pointer_tool =
                    Some(PathBuf::from(args.next().ok_or("Missing pointer tool")?))
            }
            Some("--output") => {
                parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--assets") => {
                parsed.assets = Some(PathBuf::from(args.next().ok_or("Missing assets")?))
            }
            Some("--inside") => parsed.inside = true,
            _ => return Err(fail(unknown)),
        }
    }
    resolve(parsed)
}
fn resolve(parsed: Parsed) -> Result<Options> {
    let Parsed {
        launcher,
        sway,
        pointer_tool,
        output,
        assets,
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
        sway: sway.ok_or("--sway required")?,
        pointer_tool: pointer_tool.ok_or("--pointer-tool required")?,
        output,
        assets,
        inside,
    })
}
