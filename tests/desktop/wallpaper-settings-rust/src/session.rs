use super::*;
pub(super) fn options() -> Result<Options> {
    let mut launcher = None;
    let mut sway = None;
    let mut pointer_tool = None;
    let mut output = None;
    let mut assets = None;
    let mut inside = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--launcher") => {
                launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--pointer-tool") => {
                pointer_tool = Some(PathBuf::from(args.next().ok_or("Missing pointer tool")?))
            }
            Some("--output") => output = Some(PathBuf::from(args.next().ok_or("Missing output")?)),
            Some("--assets") => assets = Some(PathBuf::from(args.next().ok_or("Missing assets")?)),
            Some("--inside") => inside = true,
            _ => return Err(fail("Unknown wallpaper-settings fixture option")),
        }
    }
    resolve(launcher, sway, pointer_tool, output, assets, inside)
}
fn resolve(
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer_tool: Option<PathBuf>,
    output: Option<PathBuf>,
    assets: Option<PathBuf>,
    inside: bool,
) -> Result<Options> {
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
#[path = "../../fixture-support/controls/isolated.rs"]
mod isolated;

pub(super) fn private_session() -> Result<()> {
    isolated::private_session("wallpaper")
}
