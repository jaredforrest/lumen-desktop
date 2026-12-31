use super::*;
#[derive(Default)]
struct Paths {
    source: Option<PathBuf>,
    output: Option<PathBuf>,
    launcher: Option<PathBuf>,
    sway: Option<PathBuf>,
    font: Option<PathBuf>,
    mesa: Option<PathBuf>,
}
impl Paths {
    fn apply(
        &mut self,
        a: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match a.to_str() {
            Some("--source") => {
                self.source = Some(PathBuf::from(args.next().ok_or("Source missing")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Output missing")?))
            }
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Launcher missing")?))
            }
            Some("--sway") => self.sway = Some(PathBuf::from(args.next().ok_or("Sway missing")?)),
            Some("--font-directory") => {
                self.font = Some(PathBuf::from(args.next().ok_or("Font missing")?))
            }
            Some("--software-driver") => {
                self.mesa = Some(PathBuf::from(args.next().ok_or("Mesa missing")?))
            }
            _ => return Err(fail(format!("Unknown option: {}", a.to_string_lossy()))),
        }
        Ok(())
    }
}
impl Opt {
    pub(super) fn parse() -> Result<Self> {
        let mut args = env::args_os().skip(1);
        let mut paths = Paths::default();
        let (mut effects, mut inside) = (false, false);
        let mut revision = String::new();
        while let Some(a) = args.next() {
            match a.to_str() {
                Some("--source-revision") => {
                    revision = args
                        .next()
                        .ok_or("Revision missing")?
                        .to_string_lossy()
                        .into_owned()
                }
                Some("--effects") => effects = true,
                Some("--inside") => inside = true,
                _ => paths.apply(&a, &mut args)?,
            }
        }
        let Paths {
            source,
            output,
            launcher,
            sway,
            font,
            mesa,
        } = paths;
        Ok(Self {
            source: if inside {
                PathBuf::from("/source")
            } else {
                source.unwrap_or(env::current_dir()?).canonicalize()?
            },
            output: output.ok_or("--output required")?,
            launcher: launcher.ok_or("--launcher required")?,
            sway: sway.ok_or("--sway required")?,
            font: font.ok_or("--font-directory required")?,
            mesa: mesa.ok_or("--software-driver required")?,
            effects,
            inside,
            revision,
        })
    }
}
pub(super) fn outer(mut o: Opt) -> Result<()> {
    let output = if o.output.is_absolute() {
        o.output.clone()
    } else {
        env::current_dir()?.join(&o.output)
    };
    fs::create_dir(&output)?;
    fs::set_permissions(&output, fs::Permissions::from_mode(0o700))?;
    o.launcher = installed(&o.launcher)?;
    o.sway = installed(&o.sway)?;
    o.font = installed(&o.font)?;
    o.mesa = installed(&o.mesa)?;
    let git = Command::new("git")
        .args(["-C", s(&o.source)?, "rev-parse", "HEAD"])
        .output()?;
    ensure(git.status.success(), "Git revision unavailable")?;
    let revision = String::from_utf8(git.stdout)?.trim().to_owned();
    let status = invoke(&o, &output, &revision)?;
    let hashes = super::provenance::hashes(&o.source)?;
    save(
        &output.join("source-provenance.json"),
        &json!({"revision":revision,"exitCode":status.code(),"sources":hashes,"launcher":o.launcher,"compositor":o.sway,
                "fontDirectory":o.font,"softwareDriver":o.mesa,"effects":o.effects}),
    )?;
    ensure(
        status.success(),
        format!("Material hierarchy fixture failed: {status}"),
    )
}
fn invoke(o: &Opt, output: &Path, revision: &String) -> Result<std::process::ExitStatus> {
    let exe = env::current_exe()?;
    let child_exe = if exe.starts_with(&o.source) {
        Path::new("/source").join(exe.strip_prefix(&o.source)?)
    } else {
        exe
    };
    let boundary = env::split_paths(&env::var_os("PATH").ok_or("PATH missing")?)
        .map(|p| p.join("lumen-application-isolation"))
        .find(|p| p.is_file())
        .ok_or("Isolation launcher unavailable")?;
    let mut cmd = Command::new(boundary);
    cmd.args(["run", "--source"])
        .arg(&o.source)
        .arg("--output")
        .arg(&output);
    if o.effects {
        cmd.arg("--software-graphics");
    }
    cmd.arg("--").arg(child_exe).arg("--inside");
    for (k, v) in [
        ("--source", o.source.display().to_string()),
        ("--output", "/artifacts".into()),
        ("--launcher", o.launcher.display().to_string()),
        ("--sway", o.sway.display().to_string()),
        ("--font-directory", o.font.display().to_string()),
        ("--software-driver", o.mesa.display().to_string()),
        ("--source-revision", revision.clone()),
    ] {
        cmd.arg(k).arg(v);
    }
    if o.effects {
        cmd.arg("--effects");
    }
    let status = cmd.status()?;
    Ok(status)
}
