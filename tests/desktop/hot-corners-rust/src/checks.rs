use super::lock::*;
use super::pointer::*;
use super::*;
pub(super) fn inner(options: &Options) -> Result<()> {
    let root = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR missing")?);
    let mut envs = env::vars().collect::<BTreeMap<_, _>>();
    let config = options.output.join("sway.conf");
    fs::write(
        &config,
        "output HEADLESS-1 resolution 1280x720 position 0 0\noutput HEADLESS-2 resolution 1280x720 position 1280 \
            0\nseat seat0 fallback true\n",
    )?;
    let mut children = Children(Vec::new());
    let (socket, version) = compositor(options, &root, &config, &mut children, &mut envs)?;
    let mut subscriber = subscribe(&socket)?;
    let pointer = start_pointer(options, &envs, &mut children)?;
    {
        let mut driver = Driver {
            pointer: &mut children.0[pointer],
            subscriber: &mut subscriber,
            envs: &envs,
        };
        hysteresis(&mut driver)?;
        adjacent(&mut driver)?;
        drag(&mut driver)?;
    }
    keyboard(options, &envs, &mut children, &mut subscriber, pointer)?;
    fullscreen(options, &envs, &mut children, &mut subscriber, pointer)?;
    locker(options, &envs, &mut children, &mut subscriber)?;
    unlock(&envs, &mut children, &mut subscriber, pointer)?;
    locked_entry(options, &envs, &mut children, &mut subscriber, pointer)?;
    release(&envs, &mut children, &mut subscriber, pointer)?;
    report(options, &mut subscriber, &version)?;
    println!("PASS native corner pointer/modifier/drag/fullscreen/adjacency/lock lifecycle");
    Ok(())
}

fn compositor(
    options: &Options,
    root: &Path,
    config: &Path,
    children: &mut Children,
    envs: &mut Environment,
) -> Result<(PathBuf, Value)> {
    children.launch(
        &options.sway,
        &[
            "--unsupported-gpu",
            "-c",
            config.to_str().ok_or("Invalid Sway config")?,
        ],
        envs,
        &options.output.join("sway.log"),
        false,
    )?;
    let socket = wait("Sway IPC socket", || first_match(root, "sway-ipc."))?;
    let wayland = wait("Wayland display", || first_wayland(root))?;
    envs.insert("SWAYSOCK".into(), socket.display().to_string());
    envs.insert(
        "WAYLAND_DISPLAY".into(),
        wayland
            .file_name()
            .ok_or("No Wayland filename")?
            .to_string_lossy()
            .into_owned(),
    );
    let version = call("swaymsg", &["-r", "-t", "get_version"], envs)?;
    require(
        version["native_hot_corners"] == true,
        "Native hot corners unavailable",
    )?;
    Ok((socket, version))
}
fn subscribe(socket: &Path) -> Result<Subscriber> {
    let mut subscriber = Subscriber::new(socket)?;
    subscriber.collect(Duration::from_millis(150))?;
    Ok(subscriber)
}
fn start_pointer(options: &Options, envs: &Environment, children: &mut Children) -> Result<usize> {
    let pointer = children.launch(
        &options.pointer,
        &["pointer", "move", "0", "0"],
        envs,
        &options.output.join("pointer.log"),
        true,
    )?;
    thread::sleep(Duration::from_millis(200));
    Ok(pointer)
}
fn report(options: &Options, subscriber: &mut Subscriber, version: &Value) -> Result<()> {
    let fields = HashSet::from([
        "kind",
        "version",
        "corner",
        "output",
        "modifiers",
        "locked",
        "fullscreen",
        "adjacent",
    ]);
    for event in &subscriber.events {
        require(
            event.as_object().is_some_and(|object| {
                object.keys().map(String::as_str).collect::<HashSet<_>>() == fields
            }),
            "Corner event fields changed",
        )?;
        require(
            event["version"] == 1
                && event["output"]
                    .as_str()
                    .is_some_and(|value| !value.is_empty())
                && ["locked", "fullscreen", "adjacent"]
                    .iter()
                    .all(|key| event[*key].is_boolean()),
            "Corner event types changed",
        )?;
    }
    fs::write(
        options.output.join("result.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &json!({"passed":true,"events":subscriber.events,"version":version})
            )?
        ),
    )?;
    Ok(())
}
