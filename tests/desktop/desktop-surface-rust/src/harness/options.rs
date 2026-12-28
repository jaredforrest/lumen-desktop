use super::*;

fn path_arg(args: &mut impl Iterator<Item = std::ffi::OsString>, label: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(args.next().ok_or_else(|| fail(label))?))
}

#[derive(Default)]
struct Flags {
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    inside: bool,
    layout: bool,
    multi_drag: bool,
    layer: String,
    skip_native_escape: bool,
    effects: bool,
}
impl Flags {
    fn read(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Self> {
        let mut flags = Self {
            layer: "bottom".to_owned(),
            ..Self::default()
        };
        while let Some(arg) = args.next() {
            flags.apply(arg.to_str(), &mut args)?;
        }
        Ok(flags)
    }
    fn apply(
        &mut self,
        arg: Option<&str>,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg {
            Some("--output") => self.output = Some(path_arg(args, "Missing output")?),
            Some("--launcher") => self.launcher = Some(path_arg(args, "Missing launcher")?),
            Some("--sway") => self.sway = Some(path_arg(args, "Missing Sway")?),
            Some("--pointer-tool") => self.pointer = Some(path_arg(args, "Missing pointer")?),

            other => self.apply_switch(other, args)?,
        }
        Ok(())
    }
    fn apply_switch(
        &mut self,
        arg: Option<&str>,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg {
            Some("--layout") => self.layout = true,
            Some("--multi-drag") => self.multi_drag = true,
            Some("--skip-native-escape") => self.skip_native_escape = true,
            Some("--inside") => self.inside = true,
            Some("--effects") => self.effects = true,
            Some("--layer") => {
                self.layer = args
                    .next()
                    .ok_or("Missing layer")?
                    .to_string_lossy()
                    .into_owned()
            }
            _ => return Err(fail("Unknown desktop surface option")),
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Options {
    pub scenario: String,
    pub output: PathBuf,
    pub launcher: PathBuf,
    pub sway: PathBuf,
    pub pointer: PathBuf,
    pub inside: bool,
    pub layout: bool,
    pub multi_drag: bool,
    pub layer: String,
    pub skip_native_escape: bool,
    pub effects: bool,
}
impl Options {
    pub fn parse() -> Result<Self> {
        let mut args = env::args_os().skip(1);
        let scenario = args
            .next()
            .ok_or("Missing desktop surface scenario")?
            .to_string_lossy()
            .into_owned();
        let Flags {
            output,
            launcher,
            sway,
            pointer,
            inside,
            layout,
            multi_drag,
            layer,
            skip_native_escape,
            effects,
        } = Flags::read(args)?;

        require(layer == "bottom" || layer == "top", "Unknown layer")?;
        require(!multi_drag || layout, "Multi-drag requires layout")?;
        Ok(Self {
            effects,
            scenario,
            output: env::current_dir()?.join(output.ok_or("--output required")?),
            launcher: launcher.ok_or("--launcher required")?.canonicalize()?,
            sway: sway.ok_or("--sway required")?.canonicalize()?,
            pointer: pointer.ok_or("--pointer-tool required")?.canonicalize()?,
            inside,
            layout,
            multi_drag,
            layer,
            skip_native_escape,
        })
    }
}
