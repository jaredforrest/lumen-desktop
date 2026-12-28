use super::*;

pub struct Options {
    pub scenario: String,
    pub output: PathBuf,
    pub launcher: PathBuf,
    pub sway: PathBuf,
    pub effects: bool,
    pub inside: bool,
    pub relationships_client: Option<PathBuf>,
}
impl Options {
    pub fn parse() -> Result<Self> {
        let mut parsed = Arguments::default();

        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some(
                    "lifecycle"
                    | "session"
                    | "recovery"
                    | "mru"
                    | "window-mru"
                    | "window-mru-baseline"
                    | "window-mru-inventory"
                    | "focus-guard"
                    | "identity"
                    | "identity-absent"
                    | "projection-probe"
                    | "projection"
                    | "projection-interaction"
                    | "projection-clear-readiness"
                    | "projection-focus"
                    | "projection-protocol"
                    | "projection-family"
                    | "projection-family-bounds"
                    | "projection-drag"
                    | "projection-lock"
                    | "focus-guard-unsupported",
                ) => parsed.scenario = Some(arg.to_string_lossy().into_owned()),
                Some("--output") => {
                    parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
                }
                Some("--launcher") => {
                    parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
                }
                Some("--sway") => {
                    parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing Sway")?))
                }
                Some("--relationships-client") => {
                    parsed.relationships_client = Some(
                        PathBuf::from(args.next().ok_or("Missing relationships client")?)
                            .canonicalize()?,
                    )
                }
                Some("--effects") => parsed.effects = true,
                Some("--inside") => parsed.inside = true,
                _ => return Err(fail(format!("Unknown argument: {}", arg.to_string_lossy()))),
            }
        }
        parsed.resolve()
    }
}
#[derive(Default)]
struct Arguments {
    scenario: Option<String>,
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    effects: bool,
    inside: bool,
    relationships_client: Option<PathBuf>,
}
impl Arguments {
    fn resolve(self) -> Result<Options> {
        let Self {
            scenario,
            output,
            launcher,
            sway,
            effects,
            inside,
            relationships_client,
        } = self;
        let output = output.ok_or("--output required")?;
        let output = if output.is_absolute() {
            output
        } else {
            env::current_dir()?.join(output)
        };
        Ok(Options {
            scenario: scenario.ok_or("Scenario required")?,
            output,
            launcher: launcher.ok_or("--launcher required")?.canonicalize()?,
            sway: sway.ok_or("--sway required")?.canonicalize()?,
            effects,
            inside,
            relationships_client,
        })
    }
}
