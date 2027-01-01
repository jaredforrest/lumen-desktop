use super::*;
#[derive(Default)]
struct Parsed {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    output: Option<PathBuf>,
    native_frame: Option<bool>,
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
            Some("--sway") => parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?)),
            Some("--output") => {
                parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            Some("--native-frame") => {
                parsed.native_frame =
                    Some(match args.next().ok_or("Missing frame mode")?.to_str() {
                        Some("on") => true,
                        Some("off") => false,
                        _ => return Err(fail("Invalid frame mode")),
                    })
            }
            Some("--effects") => parsed.effects = true,
            Some("--inside") => parsed.inside = true,
            _ => return Err(fail("Unknown consumer-fit fixture option")),
        }
    }
    resolve_options(parsed)
}
fn resolve_options(parsed: Parsed) -> Result<Options> {
    let Parsed {
        launcher,
        sway,
        output,
        native_frame,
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
        sway: sway.ok_or("--sway required")?,
        output,
        native_frame: native_frame.ok_or("--native-frame required")?,
        effects,
        inside,
    })
}
