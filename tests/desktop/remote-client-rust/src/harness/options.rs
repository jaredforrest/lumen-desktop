use super::*;
const TOOLS: &[&str] = &[
    "launcher",
    "sway",
    "keyboard",
    "font-config",
    "software-driver",
    "audio",
    "remmina",
    "wayvnc",
    "tls",
    "at-spi-prefix",
    "keyring",
    "icons",
    "openssh",
    "rdp",
    "xserver",
    "adapter",
    "isolation",
    "posix-shell",
];
#[derive(Default)]
pub struct Options {
    pub tools: BTreeMap<String, PathBuf>,
    pub output: PathBuf,
    pub source: PathBuf,
    pub protocol: String,
    pub scenario: String,
    pub inside: bool,
    pub effects: bool,
}
impl Options {
    pub fn parse() -> Result<Self> {
        let mut o = Self {
            protocol: "vnc".into(),
            scenario: "authenticated".into(),
            source: env::current_dir()?,
            ..Self::default()
        };
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            Self::argument(&mut o, &arg, &mut args)?;
        }
        Self::validate(&o)?;
        Ok(o)
    }
    fn argument(o: &mut Self, arg: &str, args: &mut impl Iterator<Item = String>) -> Result<()> {
        match arg {
            "--inside" => o.inside = true,
            "--effects" => o.effects = true,
            "--output" => o.output = PathBuf::from(args.next().ok_or("Missing output")?),
            "--source" => o.source = PathBuf::from(args.next().ok_or("Missing source")?),
            "--protocol" => o.protocol = args.next().ok_or("Missing protocol")?,
            "--scenario" => o.scenario = args.next().ok_or("Missing scenario")?,
            _ => Self::tool_argument(o, arg, args)?,
        }
        Ok(())
    }
    fn tool_argument(
        o: &mut Self,
        arg: &str,
        args: &mut impl Iterator<Item = String>,
    ) -> Result<()> {
        let name = arg
            .strip_prefix("--")
            .filter(|name| TOOLS.contains(name) || ["xrdp", "x11vnc"].contains(name))
            .ok_or("Unknown fixture option")?;
        let path = PathBuf::from(args.next().ok_or("Missing tool")?).canonicalize()?;
        ensure(
            path.starts_with("/nix/store") && path.exists(),
            "Immutable tool required",
        )?;
        o.tools.insert(name.into(), path);
        Ok(())
    }
    fn validate(o: &Self) -> Result<()> {
        ensure(
            TOOLS.iter().all(|key| o.tools.contains_key(*key)),
            "All pinned fixture tools required",
        )?;
        ensure(
            ["vnc", "rdp", "ssh"].contains(&o.protocol.as_str()),
            "Unknown protocol",
        )?;
        ensure(
            [
                "authenticated",
                "wrong-identity",
                "wrong-password",
                "interactions",
                "text-clipboard",
                "legacy-clipboard",
                "legacy-clipboard-close",
            ]
            .contains(&o.scenario.as_str()),
            "Unknown scenario",
        )?;
        ensure(
            !o.viewer_workflow() || o.protocol != "ssh",
            "Viewer interactions require VNC or RDP",
        )?;
        ensure(
            !o.viewer_workflow()
                || o.protocol != "rdp"
                || ["xrdp", "x11vnc"]
                    .iter()
                    .all(|name| o.tools.contains_key(*name)),
            "RDP clipboard acceptance requires actual channel and backend servers",
        )?;
        ensure(!o.output.as_os_str().is_empty(), "Fresh output required")?;
        ensure(
            !o.legacy_clipboard_workflow()
                || (o.protocol == "vnc" && o.tools.contains_key("x11vnc")),
            "Legacy clipboard acceptance requires VNC and the actual X11 server",
        )?;
        Ok(())
    }
    pub fn tool(&self, name: &str) -> PathBuf {
        self.tools[name].clone()
    }
    pub fn viewer_workflow(&self) -> bool {
        ["interactions", "text-clipboard"].contains(&self.scenario.as_str())
    }
    pub fn legacy_clipboard_workflow(&self) -> bool {
        ["legacy-clipboard", "legacy-clipboard-close"].contains(&self.scenario.as_str())
    }
}
