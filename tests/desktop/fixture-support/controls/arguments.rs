use super::*;
use std::ffi::OsString;

pub(super) struct Common {
    pub launcher: PathBuf,
    pub sway: PathBuf,
    pub pointer_tool: PathBuf,
    pub output: PathBuf,
    pub assets: Option<PathBuf>,
    pub effects: bool,
    pub inside: bool,
}

pub(super) struct Extra<'a> {
    pub name: &'static str,
    pub missing: &'static str,
    pub path: &'a mut Option<PathBuf>,
}

pub(super) fn parse(
    mut args: impl Iterator<Item = OsString>,
    unknown: &'static str,
    extras: &mut [Extra<'_>],
) -> Result<Common> {
    let (mut launcher, mut sway, mut pointer_tool) = (None, None, None);
    let (mut output, mut assets) = (None, None);
    let (mut effects, mut inside) = (false, false);
    while let Some(arg) = args.next() {
        let (slot, missing) = match arg.to_str() {
            Some("--launcher") => (&mut launcher, "Missing launcher"),
            Some("--sway") => (&mut sway, "Missing sway"),
            Some("--pointer-tool") => (&mut pointer_tool, "Missing pointer tool"),
            Some("--output") => (&mut output, "Missing output"),
            Some("--assets") => (&mut assets, "Missing assets"),
            Some("--effects") => {
                effects = true;
                continue;
            }
            Some("--inside") => {
                inside = true;
                continue;
            }
            name => {
                let extra = extras
                    .iter_mut()
                    .find(|option| Some(option.name) == name)
                    .ok_or_else(|| fail(unknown))?;
                (&mut *extra.path, extra.missing)
            }
        };
        *slot = Some(PathBuf::from(args.next().ok_or(missing)?));
    }
    let output = output_path(output)?;
    Ok(Common {
        output,
        launcher: launcher.ok_or("--launcher required")?,
        sway: sway.ok_or("--sway required")?,
        pointer_tool: pointer_tool.ok_or("--pointer-tool required")?,
        assets,
        effects,
        inside,
    })
}

fn output_path(output: Option<PathBuf>) -> Result<PathBuf> {
    let output = output.ok_or("--output required")?;
    if output.is_absolute() {
        Ok(output)
    } else {
        Ok(env::current_dir()?.join(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_paths_and_independent_switches() -> Result<()> {
        let mut provider = None;
        let args = [
            "--inside",
            "--provider",
            "test provider",
            "--output",
            "out",
            "--sway",
            "s",
            "--launcher",
            "l",
            "--pointer-tool",
            "p",
            "--assets",
            "a",
        ];
        let parsed = parse(
            args.into_iter().map(OsString::from),
            "unknown",
            &mut [Extra {
                name: "--provider",
                missing: "Missing provider",
                path: &mut provider,
            }],
        )?;
        assert!(parsed.inside && !parsed.effects);
        assert_eq!(parsed.output, env::current_dir()?.join("out"));
        assert_eq!(parsed.assets, Some(PathBuf::from("a")));
        assert_eq!(provider, Some(PathBuf::from("test provider")));
        Ok(())
    }

    #[test]
    fn rejects_foreign_or_incomplete_flags() {
        for (arg, error) in [("--lock", "unknown"), ("--sway", "Missing sway")] {
            let parsed = parse(std::iter::once(OsString::from(arg)), "unknown", &mut []);
            assert!(matches!(parsed,Err(e) if e.to_string()==error));
        }
    }
}
