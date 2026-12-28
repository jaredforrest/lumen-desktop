use super::*;
pub(super) struct Options {
    pub(super) scenario: String,
    pub(super) launcher: PathBuf,
    pub(super) sway: PathBuf,
    pub(super) client: Option<PathBuf>,
    pub(super) pointer: Option<PathBuf>,
    pub(super) keyboard: Option<PathBuf>,
    pub(super) font_config: Option<PathBuf>,
    pub(super) software_driver: Option<PathBuf>,
    pub(super) effects: bool,
    pub(super) output: PathBuf,
}

#[derive(Default)]
struct Arguments {
    scenario: Option<String>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    pointer: Option<PathBuf>,
    client: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    font_config: Option<PathBuf>,
    software_driver: Option<PathBuf>,
    output: Option<PathBuf>,

    effects: bool,
}
impl Arguments {
    fn read(
        &mut self,
        arg: &str,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        if arg == "--effects" {
            self.effects = true;
            return Ok(());
        }
        let (slot, error) = match arg {
            "--launcher" => (&mut self.launcher, "Missing launcher"),
            "--sway" => (&mut self.sway, "Missing sway"),
            "--client" => (&mut self.client, "Missing client"),
            "--pointer-tool" => (&mut self.pointer, "Missing pointer"),
            "--keyboard" => (&mut self.keyboard, "Missing keyboard"),
            "--font-config" => (&mut self.font_config, "Missing font config"),
            "--software-driver" => (&mut self.software_driver, "Missing software driver"),
            "--output" => (&mut self.output, "Missing output"),
            name => {
                self.scenario = Some(scenarios::lookup(name)?.name.to_owned());
                return Ok(());
            }
        };
        *slot = Some(PathBuf::from(args.next().ok_or(error)?));
        Ok(())
    }
}
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut parsed = Arguments::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            parsed.read(&arg.to_string_lossy(), &mut args)?;
        }
        Self::resolve(parsed)
    }
    fn resolve(parsed: Arguments) -> Result<Self> {
        let Arguments {
            scenario,
            launcher,
            sway,
            client,
            pointer,
            keyboard,
            font_config,
            software_driver,
            effects,
            output,
        } = parsed;
        let output = output.ok_or("Missing output")?;
        let output = if output.is_absolute() {
            output
        } else {
            env::current_dir()?.join(output)
        };
        Ok(Self {
            scenario: scenario.ok_or("Missing scenario")?,
            launcher: launcher.ok_or("Missing launcher")?.canonicalize()?,
            sway: sway.ok_or("Missing sway")?.canonicalize()?,
            client: client.map(|p| p.canonicalize()).transpose()?,
            pointer: pointer.map(|p| p.canonicalize()).transpose()?,
            keyboard: keyboard.map(|p| p.canonicalize()).transpose()?,
            font_config: font_config.map(|p| p.canonicalize()).transpose()?,
            software_driver: software_driver.map(|p| p.canonicalize()).transpose()?,
            effects,
            output,
        })
    }
}
