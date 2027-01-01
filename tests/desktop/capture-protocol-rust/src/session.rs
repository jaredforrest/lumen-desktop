use super::*;

pub(super) fn options() -> Result<Options> {
    let mut pipewire = None;
    let mut observer = None;
    let mut output = None;
    let mut parent_net = None;
    let mut inside = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--pipewire") => {
                pipewire = Some(PathBuf::from(args.next().ok_or("Missing PipeWire path")?))
            }
            Some("--observer") => {
                observer = Some(PathBuf::from(args.next().ok_or("Missing observer path")?))
            }
            Some("--output") => {
                output = Some(PathBuf::from(args.next().ok_or("Missing output path")?))
            }
            Some("--parent-net") => {
                parent_net = Some(
                    args.next()
                        .ok_or("Missing parent namespace")?
                        .to_string_lossy()
                        .into_owned(),
                )
            }
            Some("--inside") => inside = true,
            _ => return Err(fail("Unknown capture protocol option")),
        }
    }
    Ok(Options {
        pipewire: pipewire.ok_or("--pipewire is required")?,
        observer: match observer {
            Some(path) => path,
            None => executable("lumen-capture-observation")?,
        },
        output,
        parent_net,
        inside,
    })
}
pub(super) fn outer(options: &Options) -> Result<()> {
    let output = options.output.as_ref().ok_or("--output is required")?;
    fs::create_dir(output)?;
    fs::set_permissions(output, fs::Permissions::from_mode(0o700))?;
    let output = fs::canonicalize(output)?;
    let pipewire = immutable(&options.pipewire, "PipeWire tools")?;
    for tool in ["pipewire", "pw-dump", "pw-cli", "pw-link"] {
        require(
            pipewire.join(tool).is_file(),
            "Pinned PipeWire tool missing",
        )?;
    }
    let observer = immutable(&options.observer, "Rust capture observer")?;
    let boundary = immutable(
        &executable("lumen-application-isolation")?,
        "Rust application boundary",
    )?;
    let source = fs::canonicalize(env::current_dir()?)?;
    let parent_net = fs::read_link("/proc/self/ns/net")?
        .to_string_lossy()
        .into_owned();
    let mut command = Command::new("timeout");
    command
        .arg("45s")
        .arg(boundary)
        .args(["run", "--source"])
        .arg(source)
        .arg("--output")
        .arg(output)
        .arg("--");
    let status = command
        .arg(env::current_exe()?)
        .args(["--inside", "--pipewire"])
        .arg(pipewire)
        .arg("--observer")
        .arg(observer)
        .arg("--parent-net")
        .arg(parent_net)
        .status()?;
    require(
        status.success(),
        &format!("Capture boundary exited {status}"),
    )
}

pub(super) fn isolation(options: &Options) -> Result<()> {
    require(
        // SAFETY: This credential query takes no arguments and returns the user ID by value.
        unsafe { libc::getuid() } != 0,
        "Capture fixture ran as root",
    )?;
    let parent = options
        .parent_net
        .as_deref()
        .ok_or("Missing parent namespace")?;
    require(
        fs::read_link("/proc/self/ns/net")?.to_string_lossy() != parent,
        "Capture fixture kept the host network namespace",
    )?;
    require(
        !Path::new("/dev/snd").exists(),
        "Host sound hardware visible",
    )?;
    let home = env::var_os("HOME").ok_or("HOME missing")?;
    let entries = fs::read_dir("/home")?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    require(entries == [PathBuf::from(home)], "Unexpected home visible")?;
    Ok(())
}
