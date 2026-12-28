use super::*;
const ALL: [&str; 7] = [
    "remote",
    "help",
    "session",
    "panel",
    "calendar",
    "notification",
    "dock",
];
pub(super) struct Options {
    pub(super) launcher: PathBuf,
    pub(super) sway: PathBuf,
    pub(super) pointer: PathBuf,
    pub(super) output: PathBuf,
    pub(super) source: PathBuf,
    pub(super) effects: bool,
    pub(super) surfaces: Vec<String>,
}
impl Options {
    pub(super) fn parse() -> Result<Self> {
        Self::parse_from(env::current_dir()?.join("res/lumen-desktop"))
    }
    fn parse_from(mut source: PathBuf) -> Result<Self> {
        let mut launcher = None;
        let mut sway = None;
        let mut pointer = None;
        let mut output = None;

        let mut effects = false;
        let mut surfaces = Vec::new();
        let mut args = env::args_os().skip(1).peekable();
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--launcher") => {
                    launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
                }
                Some("--sway") => sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
                Some("--pointer-tool") => {
                    pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
                }
                Some("--output") => {
                    output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
                }
                Some("--source") => source = PathBuf::from(args.next().ok_or("Missing source")?),
                Some("--effects") => effects = true,
                Some("--surfaces") => {
                    read_surfaces(&mut args, &mut surfaces)?;
                }
                _ => {
                    return Err(fail(format!(
                        "Unknown transparency option: {}",
                        arg.to_string_lossy()
                    )));
                }
            }
        }
        Self::finish(launcher, sway, pointer, output, source, effects, surfaces)
    }
    fn finish(
        launcher: Option<PathBuf>,
        sway: Option<PathBuf>,
        pointer: Option<PathBuf>,
        output: Option<PathBuf>,
        source: PathBuf,
        effects: bool,
        surfaces: Vec<String>,
    ) -> Result<Self> {
        let output = output.ok_or("--output required")?;
        Ok(Self {
            launcher: launcher.ok_or("--launcher required")?,
            sway: sway.ok_or("--sway required")?,
            pointer: pointer.ok_or("--pointer-tool required")?,
            output: if output.is_absolute() {
                output
            } else {
                env::current_dir()?.join(output)
            },
            source,
            effects,
            surfaces: if surfaces.is_empty() {
                ALL.iter().map(|s| (*s).to_owned()).collect()
            } else {
                surfaces
            },
        })
    }
}
fn read_surfaces(
    args: &mut std::iter::Peekable<impl Iterator<Item = std::ffi::OsString>>,
    surfaces: &mut Vec<String>,
) -> Result<()> {
    while args
        .peek()
        .is_some_and(|v| !v.to_string_lossy().starts_with("--"))
    {
        let value = args.next().unwrap().to_string_lossy().into_owned();
        ensure(
            ALL.contains(&value.as_str()),
            format!("Unknown surface {value}"),
        )?;
        surfaces.push(value);
    }
    Ok(())
}
