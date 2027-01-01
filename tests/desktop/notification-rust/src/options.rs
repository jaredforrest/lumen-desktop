use super::*;
#[derive(Default)]
struct Parsed {
    scenario: Option<String>,
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    lock_client: Option<PathBuf>,
    frame_tool: Option<PathBuf>,
    effects: bool,
    inside: bool,
}
impl Options {
    pub(super) fn parse() -> Result<Self> {
        let mut parsed = Parsed::default();
        let mut args = env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("lock" | "recovery" | "focus-presentation") => {
                    parsed.scenario = Some(arg.to_string_lossy().into_owned())
                }
                Some("--output") => {
                    parsed.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
                }
                Some("--launcher") => {
                    parsed.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
                }
                Some("--sway") => {
                    parsed.sway = Some(PathBuf::from(args.next().ok_or("Missing sway")?))
                }
                Some("--lock-client") => {
                    parsed.lock_client =
                        Some(PathBuf::from(args.next().ok_or("Missing lock client")?))
                }
                Some("--frame-tool") => {
                    parsed.frame_tool =
                        Some(PathBuf::from(args.next().ok_or("Missing frame tool")?))
                }
                Some("--effects") => parsed.effects = true,
                Some("--inside") => parsed.inside = true,
                _ => return Err(fail(format!("Unknown argument {}", arg.to_string_lossy()))),
            }
        }
        Self::resolve(parsed)
    }
    fn resolve(parsed: Parsed) -> Result<Self> {
        let Parsed {
            scenario,
            output,
            launcher,
            sway,
            lock_client,
            frame_tool,
            effects,
            inside,
        } = parsed;
        let output = output.ok_or("Missing output")?;
        let output = if output.is_absolute() {
            output
        } else {
            env::current_dir()?.join(output)
        };
        Ok(Self {
            scenario: scenario.ok_or("Missing scenario")?,
            output,
            launcher: launcher.ok_or("Missing launcher")?.canonicalize()?,
            sway: sway.ok_or("Missing sway")?.canonicalize()?,
            lock_client: lock_client.map(|p| p.canonicalize()).transpose()?,
            frame_tool: frame_tool.map(|p| p.canonicalize()).transpose()?,
            effects,
            inside,
        })
    }
    pub(super) fn arguments(&self) -> Vec<String> {
        let mut result = vec![
            self.scenario.clone(),
            "--output".into(),
            path(&self.output),
            "--launcher".into(),
            path(&self.launcher),
            "--sway".into(),
            path(&self.sway),
        ];
        if let Some(value) = &self.lock_client {
            result.extend(["--lock-client".into(), path(value)]);
        }
        if let Some(value) = &self.frame_tool {
            result.extend(["--frame-tool".into(), path(value)]);
        }
        if self.effects {
            result.push("--effects".into());
        }
        result.push("--inside".into());
        result
    }
}
