use super::*;

pub(super) struct Opt {
    pub(super) launcher: PathBuf,
    pub(super) sway: PathBuf,
    pub(super) pointer: PathBuf,
    pub(super) output: PathBuf,
    pub(super) effects: bool,
}
impl Opt {
    pub(super) fn parse(label: &str) -> Result<Self> {
        let mut launcher = None;
        let mut sway = None;
        let mut pointer = None;
        let mut output = None;
        let mut effects = false;
        let mut a = env::args_os().skip(1);
        while let Some(v) = a.next() {
            match v.to_str() {
                Some("--launcher") => launcher = Some(PathBuf::from(a.next().ok_or("launcher")?)),
                Some("--sway") => sway = Some(PathBuf::from(a.next().ok_or("sway")?)),
                Some("--pointer-tool") => pointer = Some(PathBuf::from(a.next().ok_or("pointer")?)),
                Some("--output") => output = Some(PathBuf::from(a.next().ok_or("output")?)),
                Some("--effects") => effects = true,
                _ => {
                    return Err(fail(format!("Unknown {label}: {}", v.to_string_lossy())));
                }
            }
        }
        Ok(Self {
            launcher: launcher.ok_or("launcher required")?,
            sway: sway.ok_or("sway required")?,
            pointer: pointer.ok_or("pointer required")?,
            output: output.ok_or("output required")?,
            effects,
        })
    }
}

pub(super) fn launch(o: &Opt, f: &mut Session, config: &Path, qml: &Path) -> Result<(usize, u32)> {
    f.launch(
        &s(&o.sway),
        &["--unsupported-gpu", "-c", &s(config)],
        "sway.log",
        false,
    )?;
    f.wait_sway(1)?;
    f.launch("wtype", &["-s", "600000"], "keyboard.log", false)?;
    let pointer = f.launch(
        &s(&o.pointer),
        &["pointer", "move", "0", "0"],
        "pointer.log",
        true,
    )?;
    let shell = f.launch("quickshell", &["-p", &s(qml)], "shell.log", false)?;
    let shell_pid = f.child_pid(shell);
    Ok((pointer, shell_pid))
}
