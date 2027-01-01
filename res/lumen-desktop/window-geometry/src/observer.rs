use super::{
    Args, AsRawFd, Duration, Instant, Path, PathBuf, Read, Result, Row, UnixStream, Value, Write,
    checked, exact, execute, fingerprint, integer, json, mapped, owned_geometry, owner_start,
    receive, run, send, socket_identity, tree,
};
fn owned_emit(args: &Args, mut value: Value) {
    value["observer"] = json!(args.observer_token);
    println!("{value}");
    let _ = std::io::stdout().flush();
}
struct Observer<'a> {
    args: &'a Args,
    owner: u32,
    start: u64,
    path: &'a Path,
    session: (u64, u64, i128),
    captured: u64,
    key: &'a str,
    store: owned_geometry::Store,
    supported: bool,
}
#[derive(Default)]
struct State {
    previous: Option<Value>,
    pending: Vec<u8>,
    armed: bool,
    capture: Option<(Value, Value, Instant)>,
}

mod events;
mod restore;

fn subscribe(path: &Path) -> Result<UnixStream> {
    let mut events = UnixStream::connect(&path).map_err(|error| error.to_string())?;
    events
        .set_read_timeout(Some(Duration::from_secs(4)))
        .map_err(|error| error.to_string())?;
    send(&mut events, 2, "[\"window\",\"output\"]")?;
    let (kind, ack) = receive(&mut events)?;
    if kind != 2 || ack["success"] != true {
        return Err("Native geometry subscription rejected".into());
    }
    Ok(events)
}

pub(super) fn owned_watch(args: &Args) -> Result<()> {
    let key = args
        .owner_key
        .as_deref()
        .ok_or("Missing owned registration")?;
    owned_geometry::owner_key(key)?;
    // SAFETY: getppid returns a PID by value and takes no pointers. The start time is checked separately.
    let owner = unsafe { libc::getppid() } as u32;
    let start = owner_start(owner)?;
    let path = PathBuf::from(std::env::var_os("SWAYSOCK").ok_or("No compositor endpoint")?);
    let session = socket_identity(&path)?;
    let first = mapped(&args.app, &args.title, owner, args.container, &path)?;
    let captured = first.node["id"]
        .as_u64()
        .ok_or("Invalid container identity")?;
    let store = owned_geometry::Store::new(None);
    let version = run(&["-t", "get_version"])?;
    let supported = version["owned_geometry_events"] == true;
    let mut events = subscribe(&path)?;
    let observer = Observer {
        args,
        owner,
        start,
        path: &path,
        session,
        captured,
        key,
        store,
        supported,
    };
    let (restored, restore_error) = observer.restore();
    let (initial_tree, initial_row) = observer.current()?;
    let mut state = State {
        previous: fingerprint(&initial_tree, &initial_row),
        ..State::default()
    };
    owned_emit(
        args,
        json!({"ready":true,"container":captured,"restored":restored,
        "persistenceSupported":supported,"restorationError":restore_error}),
    );
    observer.observe(&mut events, &mut state)
}
impl Observer<'_> {
    fn current(&self) -> Result<(Value, Row)> {
        if owner_start(self.owner)? != self.start || socket_identity(self.path)? != self.session {
            return Err("Owned geometry session changed".into());
        }
        let tree = tree()?;
        let row = exact(&tree, &self.args.app, &self.args.title, self.owner, self.captured)?;
        Ok((tree, row))
    }
    fn observe(&self, events: &mut UnixStream, state: &mut State) -> Result<()> {
        let Self {
            owner,
            start,
            path,
            session,
            ..
        } = *self;
        loop {
            if owner_start(owner)? != start || socket_identity(&path)? != session {
                return Err("Owned geometry session changed".into());
            }
            let timeout = state
                .capture
                .as_ref()
                .map(|(_, _, until)| {
                    until
                        .saturating_duration_since(Instant::now())
                        .as_millis()
                        .min(i32::MAX as u128) as i32
                })
                .unwrap_or(-1);
            let mut fds = [
                // SAFETY: the two initialized pollfd entries remain writable until poll returns.
                libc::pollfd {
                    fd: events.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
                // SAFETY: the two initialized pollfd entries remain writable until poll returns.
                libc::pollfd {
                    fd: 0,
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: the two initialized pollfd entries remain writable until poll returns.
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout) };
            if ready < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err("Owned geometry observation failed".into());
            }

            self.persist(state)?;
            if fds[1].revents & libc::POLLIN != 0 && !self.input(state)? {
                return Ok(());
            }
            if fds[0].revents & libc::POLLIN != 0 {
                self.geometry(events, state)?;
            }
        }
    }
    fn persist(&self, state: &mut State) -> Result<()> {
        let Self {
            args,
            captured,
            ref store,
            key,
            ..
        } = *self;
        if state
            .capture
            .as_ref()
            .is_some_and(|(_, _, until)| Instant::now() >= *until)
        {
            let (tree, row) = self.current()?;
            if let Some((placement, stamp, _)) = state.capture.take() {
                if owned_geometry::enabled()
                    && owned_geometry::eligible(&row)
                    && fingerprint(&tree, &row) == Some(stamp)
                {
                    match store.put(key, &placement) {
                        Ok(_) => owned_emit(args, json!({"remembered":true,"container":captured})),
                        Err(error) => owned_emit(args, json!({"storageError":error})),
                    }
                }
            }
        }
        Ok(())
    }
}
