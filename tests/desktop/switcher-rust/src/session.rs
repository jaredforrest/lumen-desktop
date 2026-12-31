use super::*;
pub(super) fn launcher_env(
    launcher: &Path,
    vars: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let result = Command::new(launcher)
        .arg("--print-env0")
        .env_clear()
        .envs(vars)
        .output()?;
    ensure(
        result.status.success(),
        "Installed launcher environment unavailable",
    )?;
    let mut output = BTreeMap::new();
    for part in result.stdout.split(|b| *b == 0) {
        if let Some((k, v)) = std::str::from_utf8(part)?.split_once('=') {
            output.insert(k.into(), v.into());
        }
    }
    Ok(output)
}
#[derive(Default)]
struct Arguments {
    scenario: Option<String>,
    launcher: Option<PathBuf>,
    action: Option<PathBuf>,
    sway: Option<PathBuf>,
    wtype: Option<PathBuf>,
    keyboard: Option<PathBuf>,
    output: Option<PathBuf>,
    effects: bool,
}
impl Arguments {
    fn path_option(
        &mut self,
        arg: &std::ffi::OsStr,
        args: &mut impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<()> {
        match arg.to_str() {
            Some("--launcher") => {
                self.launcher = Some(PathBuf::from(args.next().ok_or("Missing launcher")?))
            }
            Some("--action") => {
                self.action = Some(PathBuf::from(args.next().ok_or("Missing action")?))
            }
            Some("--sway") => {
                self.sway = Some(PathBuf::from(args.next().ok_or("Missing compositor")?))
            }
            Some("--wtype") => {
                self.wtype = Some(PathBuf::from(args.next().ok_or("Missing wtype")?))
            }
            Some("--keyboard") => {
                self.keyboard = Some(PathBuf::from(args.next().ok_or("Missing keyboard")?))
            }
            Some("--output") => {
                self.output = Some(PathBuf::from(args.next().ok_or("Missing output")?))
            }
            _ => {
                return Err(fail(format!(
                    "Unknown switcher fixture option {}",
                    arg.to_string_lossy()
                )));
            }
        }
        Ok(())
    }
}
pub(super) fn options() -> Result<Options> {
    let mut parsed = Arguments::default();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("model" | "installed" | "layout") => {
                parsed.scenario = Some(arg.to_string_lossy().into_owned())
            }
            Some("--effects") => parsed.effects = true,
            _ => parsed.path_option(&arg, &mut args)?,
        }
    }
    let Arguments {
        scenario,
        launcher,
        action,
        sway,
        wtype,
        keyboard,
        output,
        effects,
    } = parsed;
    let wtype = wtype.unwrap_or_else(|| PathBuf::from("wtype"));
    let output = output.ok_or("Output required")?;
    let output = if output.is_absolute() {
        output
    } else {
        env::current_dir()?.join(output)
    };
    Ok(Options {
        scenario: scenario.ok_or("Select model, installed or layout")?,
        launcher,
        action,
        sway: sway.ok_or("Compositor required")?,
        wtype,
        keyboard,
        output,
        effects,
    })
}
pub(super) fn setup(opt: Options) -> Result<Context> {
    fs::create_dir(&opt.output)?;
    let root = PrivateRoot::new()?;
    let vars = environment(&opt, &root)?;
    let swaymsg = opt
        .sway
        .parent()
        .ok_or("Compositor bin missing")?
        .join("swaymsg");
    let mut ctx = Context {
        opt,
        root,
        vars,
        swaymsg,
        procs: Vec::new(),
    };
    let conf = ctx.root.0.join("bus.conf");
    fs::write(
        &conf,
        format!(
            "<busconfig><type>session</type><listen>unix:tmpdir={}</listen><policy context=\"default\"><allow \
                own=\"*\"/><allow send_destination=\"*\"/><allow receive_sender=\"*\"/></policy></busconfig>",
            ctx.root.0.display()
        ),
    )?;
    let log = File::create(ctx.opt.output.join("bus.log"))?;
    let mut bus = Command::new("dbus-daemon")
        .args([
            "--nofork",
            "--print-address=1",
            &format!("--config-file={}", conf.display()),
        ])
        .env_clear()
        .envs(&ctx.vars)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log))
        .process_group(0)
        .spawn()?;
    let address = BufReader::new(bus.stdout.take().ok_or("Bus stdout missing")?)
        .lines()
        .next()
        .ok_or("Bus address missing")??;
    ensure(address.starts_with("unix:"), "Private bus address invalid")?;
    ctx.procs.push(Managed(bus));
    ctx.vars.insert("DBUS_SESSION_BUS_ADDRESS".into(), address);
    Ok(ctx)
}
fn environment(opt: &Options, root: &PrivateRoot) -> Result<BTreeMap<String, String>> {
    let mut vars: BTreeMap<String, String> = env::vars().collect();
    vars.insert("HOME".into(), path(&root.0));
    vars.insert("XDG_RUNTIME_DIR".into(), path(&root.0));
    for name in ["CONFIG", "STATE", "CACHE", "DATA"] {
        let dir = root.0.join(name.to_lowercase());
        fs::create_dir(&dir)?;
        vars.insert(format!("XDG_{name}_HOME"), path(&dir));
    }
    for name in [
        "SWAYSOCK",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        vars.remove(name);
    }
    vars.insert(
        "DBUS_SYSTEM_BUS_ADDRESS".into(),
        format!("unix:path={}", root.0.join("no-system-bus").display()),
    );
    if opt.scenario != "model" {
        let launcher = opt.launcher.as_ref().ok_or("Installed launcher required")?;
        for (k, v) in launcher_env(launcher, &vars)? {
            vars.insert(k, v);
        }
    }
    Ok(vars)
}
