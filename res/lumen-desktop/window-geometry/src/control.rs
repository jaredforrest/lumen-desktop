use super::{
    Args, Path, PathBuf, Result, Row, UnixStream, Value, checked, exact, fit, json, mapped,
    matching, owned_watch, owner_start, preferred, receive, rect, run, send, socket_identity, tree,
};

pub(super) fn execute(args: &Args) -> Result<Value> {
    // SAFETY: getppid returns a PID by value and takes no pointers. The start time is checked separately.
    let owner = unsafe { libc::getppid() } as u32;
    let start = owner_start(owner)?;
    let path = PathBuf::from(std::env::var_os("SWAYSOCK").ok_or("No compositor endpoint")?);
    let session = socket_identity(&path)?;
    let preferred_supported = if args.preferred.is_some() {
        run(&["-t", "get_version"])?["native_preferred_zoom"] == true
    } else {
        false
    };
    let first = mapped(&args.app, &args.title, owner, args.container, &path)?;
    let captured = (
        &first.node["id"],
        &first.node["pid"],
        &first.node["app_id"],
        &first.node["name"],
    );
    let second = exact(
        &tree()?,
        &args.app,
        &args.title,
        owner,
        first.node["id"]
            .as_u64()
            .ok_or("Invalid container identity")?,
    )?;
    let actual = (
        &second.node["id"],
        &second.node["pid"],
        &second.node["app_id"],
        &second.node["name"],
    );
    if captured != actual || owner_start(owner)? != start || socket_identity(&path)? != session {
        return Err("Owned window identity changed before fitting".into());
    }
    apply(args, &second, owner, start, preferred_supported)
}
fn apply(
    args: &Args,
    second: &Row,
    owner: u32,
    start: u64,
    preferred_supported: bool,
) -> Result<Value> {
    let (mut result, mut command) = fit(
        second,
        (args.outer_width, args.outer_height),
        (args.min_width, args.min_height),
        args.margins,
    )?;
    result["container"] = second.node["id"].clone();
    result["pid"] = json!(owner);
    result["processStart"] = json!(start);
    result["app"] = json!(args.app);
    result["title"] = json!(args.title);
    if let Some((width, height)) = args.preferred {
        let registration = preferred(second, width, height)?;
        result["preferredSizeSupported"] = json!(preferred_supported);
        if preferred_supported {
            command = Some(match command {
                Some(fit) => format!("{registration}; {fit}"),
                None => registration,
            });
            result["preferredSize"] = json!({"width":width,"height":height});
        }
    }
    if let Some(command) = command {
        checked(&command)?;
    }
    Ok(result)
}

type Area = (Value, i64, i64, i64, i64);
fn report(
    args: &Args,
    owner: u32,
    captured: &mut Option<u64>,
    previous: &mut Option<Area>,
) -> Result<()> {
    let live = tree()?;
    let rows = matching(&live, &args.app, &args.title, owner, captured.unwrap_or(0));
    if rows.len() == 1 {
        let row = exact(&live, &args.app, &args.title, owner, captured.unwrap_or(0))?;
        if captured.is_none() {
            *captured = row.node["id"].as_u64();
        }
        if let Some(workspace) = row
            .presentation_workspace
            .as_ref()
            .or(row.workspace.as_ref())
        {
            let area = rect(&workspace["rect"], "workspace rectangle")?;
            let fingerprint = (
                workspace["id"].clone(),
                area.x,
                area.y,
                area.width,
                area.height,
            );
            if previous.as_ref() != Some(&fingerprint) {
                *previous = Some(fingerprint);
                println!(
                    "{}",
                    json!({"changed":true,"container":captured,"pid":owner,"app":args.app,"title":args.title,
                            "workspace":workspace["id"],"area":{"x":area.x,"y":area.y,"width":area.width,
                                "height":area.height}})
                );
            }
        }
    }
    Ok(())
}
pub(super) fn watch(args: &Args) -> Result<()> {
    if args.owner_key.is_some() {
        return owned_watch(args);
    }
    // SAFETY: getppid returns a PID by value and takes no pointers. The start time is checked separately.
    let owner = unsafe { libc::getppid() } as u32;
    let start = owner_start(owner)?;
    let path = PathBuf::from(std::env::var_os("SWAYSOCK").ok_or("No compositor endpoint")?);
    let session = socket_identity(&path)?;
    let mut captured = if args.container == 0 {
        None
    } else {
        Some(args.container)
    };
    let mut previous: Option<(Value, i64, i64, i64, i64)> = None;
    let mut events = subscribe(&path)?;
    println!("{}", json!({"ready":true}));
    loop {
        if owner_start(owner)? != start || socket_identity(&path)? != session {
            return Err("Owned geometry session changed".into());
        }
        report(args, owner, &mut captured, &mut previous)?;
        let (kind, event) = receive(&mut events)?;
        if !matches!(kind, 0x8000_0003 | 0x8000_0001 | 0x8000_0000) || !event.is_object() {
            return Err("Invalid native geometry event".into());
        }
    }
}
fn subscribe(path: &Path) -> Result<UnixStream> {
    let mut events = UnixStream::connect(&path).map_err(|error| error.to_string())?;
    send(&mut events, 2, "[\"window\",\"workspace\",\"output\"]")?;
    let (kind, ack) = receive(&mut events)?;
    if kind != 2 || ack["success"] != true {
        return Err("Native geometry subscription rejected".into());
    }
    Ok(events)
}
