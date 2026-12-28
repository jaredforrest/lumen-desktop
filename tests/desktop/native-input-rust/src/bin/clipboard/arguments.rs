use super::*;

#[derive(Default)]
struct Arguments {
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    producer: Option<PathBuf>,
    observer: Option<PathBuf>,
    pointer: Option<PathBuf>,
    output: Option<PathBuf>,
    source: PathBuf,
    effects: bool,
}
impl Arguments {
    fn apply(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?)),
            Some("--producer") => {
                self.producer = Some(PathBuf::from(args.next().ok_or("Missing producer")?))
            }
            Some("--observer") => {
                self.observer = Some(PathBuf::from(args.next().ok_or("Missing observer")?))
            }
            Some("--pointer-tool") => {
                self.pointer = Some(PathBuf::from(args.next().ok_or("Missing pointer")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            _ => self.switch(arg, args)?,
        }
        Ok(())
    }
    fn switch(
        &mut self,
        arg: std::ffi::OsString,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--source") => self.source = PathBuf::from(args.next().ok_or("Missing source")?),
            Some("--effects") => self.effects = true,
            _ => {
                return Err(fail(format!(
                    "Unknown clipboard option: {}",
                    arg.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}

impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut flags = Arguments {
            source: env::current_dir()?.join("res/lumen-desktop"),
            ..Arguments::default()
        };

        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            flags.apply(arg, &mut args)?;
        }
        let Arguments {
            launcher,
            sway,
            producer,
            observer,
            pointer,
            output,
            source,
            effects,
        } = flags;
        let output = output.ok_or("--output required")?;
        Ok(Self {
            launcher: launcher.ok_or("--launcher required")?,
            sway: sway.ok_or("--sway required")?,
            producer: producer.ok_or("--producer required")?,
            observer: observer.ok_or("--observer required")?,
            pointer: pointer.ok_or("--pointer-tool required")?,
            output: if output.is_absolute() {
                output
            } else {
                env::current_dir()?.join(output)
            },
            source,
            effects,
        })
    }
}
