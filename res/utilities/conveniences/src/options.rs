use super::{PathBuf, Result};

#[derive(Default)]
pub(super) struct Options {
    pub(super) mode: Option<String>,
    pub(super) action: Option<String>,
    pub(super) delay: Option<u32>,
    pub(super) geometry: Option<String>,
    pub(super) output: Option<String>,
    pub(super) directory: Option<PathBuf>,
    pub(super) audio: Option<String>,
    pub(super) stop: bool,
}
fn delay(value: String) -> Result<u32> {
    let delay = value.parse::<u32>().map_err(|_| "Invalid delay")?;
    if delay > 30 {
        return Err("Invalid delay".into());
    }
    Ok(delay)
}
fn apply(
    options: &mut Options,
    option: &str,
    value: impl FnOnce() -> Result<String>,
) -> Result<()> {
    let target = match option {
        "--mode" => &mut options.mode,
        "--action" => &mut options.action,
        "--geometry" => &mut options.geometry,
        "--output" => &mut options.output,
        "--audio" => &mut options.audio,
        "--delay" => {
            options.delay = Some(delay(value()?)?);
            return Ok(());
        }
        "--directory" => {
            options.directory = Some(PathBuf::from(value()?));
            return Ok(());
        }
        "--stop" => {
            options.stop = true;
            return Ok(());
        }
        _ => return Err(format!("Unknown option: {option}")),
    };
    *target = Some(value()?);
    Ok(())
}
pub(super) fn parse(args: &[String]) -> Result<Options> {
    let mut options = Options::default();
    let mut iter = args.iter();
    while let Some(option) = iter.next() {
        apply(&mut options, option, || {
            iter.next()
                .cloned()
                .ok_or_else(|| format!("Missing value for {option}"))
        })?;
    }
    Ok(options)
}
