use super::*;

impl Options {
    fn arguments() -> Result<(BTreeMap<String, PathBuf>, bool)> {
        let mut args = env::args_os().skip(1);
        let mut values = BTreeMap::new();
        let mut inside = false;
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--inside") => inside = true,
                Some(key) if key.starts_with("--") => {
                    values.insert(
                        key.to_owned(),
                        PathBuf::from(args.next().ok_or("Missing vault option value")?),
                    );
                }
                _ => return Err(fail("Invalid vault option")),
            }
        }
        Ok((values, inside))
    }
    pub(super) fn parse() -> Result<Self> {
        let (mut values, inside) = Self::arguments()?;
        let mut required = |name: &str| {
            values
                .remove(name)
                .ok_or_else(|| fail(format!("{name} required")))
        };
        let output = required("--output")?;
        Ok(Self {
            server: required("--server")?,
            web: required("--web")?,
            cli: required("--cli")?,
            browser: required("--browser")?,
            bus: required("--bus")?,
            tls_tool: required("--tls-tool")?,
            trust_tool: required("--trust-tool")?,
            font_config: required("--font-config")?,
            output: if output.is_absolute() {
                output
            } else {
                env::current_dir()?.join(output)
            },
            inside,
        })
    }
    fn tools(&self) -> [(&'static str, &Path); 8] {
        [
            ("--server", &self.server),
            ("--web", &self.web),
            ("--cli", &self.cli),
            ("--browser", &self.browser),
            ("--bus", &self.bus),
            ("--tls-tool", &self.tls_tool),
            ("--trust-tool", &self.trust_tool),
            ("--font-config", &self.font_config),
        ]
    }
}
fn pin_tools(o: &mut Options) -> Result<()> {
    let tools = o.tools().map(|(name, path)| (name, path.to_path_buf()));
    for (name, path) in tools {
        let canonical = pinned_tool(&path, name)?;
        match name {
            "--server" => o.server = canonical,
            "--web" => o.web = canonical,
            "--cli" => o.cli = canonical,
            "--browser" => o.browser = canonical,
            "--bus" => o.bus = canonical,
            "--tls-tool" => o.tls_tool = canonical,
            "--trust-tool" => o.trust_tool = canonical,
            "--font-config" => o.font_config = canonical,
            _ => unreachable!(),
        }
    }
    Ok(())
}
pub(super) fn outer(mut o: Options) -> Result<()> {
    pin_tools(&mut o)?;
    fs::create_dir(&o.output)?;
    fs::set_permissions(&o.output, fs::Permissions::from_mode(0o700))?;
    let source = env::current_dir()?.canonicalize()?;
    let exe = env::current_exe()?;
    let executable = if exe.starts_with(&source) {
        Path::new("/source").join(exe.strip_prefix(&source)?)
    } else {
        exe
    };
    let mut command = Command::new("lumen-application-isolation");
    command
        .arg("run")
        .arg("--source")
        .arg(source)
        .arg("--output")
        .arg(&o.output)
        .arg("--")
        .arg(executable)
        .arg("--inside")
        .arg("--output")
        .arg("/artifacts");
    for (name, path) in o.tools() {
        command.arg(name).arg(path);
    }
    let status = command.status()?;
    if !status.success() {
        return Err(fail(format!(
            "Disposable vault compatibility failed: {status}"
        )));
    }
    Ok(())
}

fn pinned_tool(path: &Path, name: &str) -> Result<PathBuf> {
    let canonical = path.canonicalize()?;
    if !canonical.starts_with("/nix/store")
        || (name == "--web" && !canonical.is_dir())
        || (name != "--web" && !canonical.is_file())
    {
        return Err(fail(format!("Pinned immutable {name} required")));
    }
    Ok(canonical)
}
