use super::{
    AsRawFd, Compositor, Duration, Lifecycle, Monitor, ObservationStore, PathBuf, Read, Result,
    UnixStream, Value, commands, epoch, fs, receive, send,
};
impl Monitor {
    pub(super) fn observe(&mut self) -> Result<()> {
        let Self {
            lifecycle, store, ..
        } = self;
        let path =
            PathBuf::from(std::env::var_os("SWAYSOCK").ok_or("No supported compositor session")?);
        let identity = epoch(&path)?;
        let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id")
            .map_err(|error| error.to_string())?;
        let runtime = PathBuf::from(
            std::env::var_os("XDG_RUNTIME_DIR").ok_or("No private desktop runtime directory")?,
        );
        *store = Some(ObservationStore::new(&runtime, &identity, boot_id.trim())?);
        let events = subscribe(&path)?;
        let mut query = query_stream(&path)?;
        if let Some(store) = store {
            let saved = store.load_state();
            lifecycle.recover(&identity, &saved.processes);
            lifecycle.activation_history = saved.history;
            lifecycle.window_history = saved.windows;
            lifecycle.prune();
        }
        send(&mut query, 7, "")?;
        let (version_kind, version) = receive(&mut query)?;
        lifecycle.native_guard_available =
            version_kind == 7 && version["native_focus_guard"].as_u64() == Some(2);
        let mut live = Compositor {
            events,
            query,
            path,
            identity,
            nodes: Vec::new(),
        };
        self.refresh(&mut live)?;
        self.lifecycle.observe_focus(&live.nodes);
        self.emit(true, "", None);
        live.events
            .set_read_timeout(None)
            .map_err(|error| error.to_string())?;
        self.drive(live)
    }

    fn drive(&mut self, mut live: Compositor) -> Result<()> {
        let mut input = Vec::new();
        loop {
            let Some(polls) = poll(&live.events, &self.lifecycle)? else {
                continue;
            };
            if polls[0].revents != 0 && self.pending(&mut live)?.is_none() {
                eprintln!("Application observer stopped: compositor shutdown");
                return Ok(());
            }
            if polls[1].revents != 0
                && !read_commands(&mut input, |data| commands::handle(data, &mut live, self))?
            {
                return Ok(());
            }
            self.lifecycle.prune();
            self.session
                .tick(&live.nodes, &mut self.lifecycle, &self.protocol);
            self.emit(true, "", None);
        }
    }
}
fn subscribe(path: &PathBuf) -> Result<UnixStream> {
    let mut events = UnixStream::connect(&path).map_err(|error| error.to_string())?;
    events
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    send(
        &mut events,
        2,
        "[\"window\",\"workspace\",\"output\",\"shutdown\"]",
    )?;
    let (kind, ack) = receive(&mut events)?;
    if kind != 2 || ack["success"] != true {
        return Err("Compositor subscription failed".into());
    }
    Ok(events)
}
fn query_stream(path: &PathBuf) -> Result<UnixStream> {
    let query = UnixStream::connect(&path).map_err(|error| error.to_string())?;
    query
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    query
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    Ok(query)
}
fn poll(events: &UnixStream, lifecycle: &Lifecycle) -> Result<Option<Vec<libc::pollfd>>> {
    let mut polls = vec![
        libc::pollfd {
            fd: events.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: libc::STDIN_FILENO,
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    for process in lifecycle.processes.values() {
        polls.push(libc::pollfd {
            fd: process.handle.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        });
    }
    // SAFETY: polls is an exclusive contiguous array of exactly the supplied number of pollfds.
    let status = unsafe { libc::poll(polls.as_mut_ptr(), polls.len() as libc::nfds_t, 1000) };
    if status < 0 {
        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            return Ok(None);
        }
        return Err("Application observation unavailable".into());
    }
    Ok(Some(polls))
}
fn read_commands(
    input: &mut Vec<u8>,
    mut handle: impl FnMut(&Value) -> Result<()>,
) -> Result<bool> {
    let mut chunk = [0_u8; 65537];
    let count = std::io::stdin()
        .read(&mut chunk)
        .map_err(|error| error.to_string())?;
    if count == 0 {
        eprintln!("Application observer stopped: request stream closed");
        return Ok(false);
    }
    input.extend_from_slice(&chunk[..count]);
    if input.len() > 65536 && !input.contains(&b'\n') {
        return Err("Application request exceeds limit".into());
    }
    while let Some(position) = input.iter().position(|byte| *byte == b'\n') {
        let line = input.drain(..=position).collect::<Vec<_>>();
        if line.len() > 65537 {
            return Err("Application request exceeds limit".into());
        }
        let data: Value = serde_json::from_slice(&line).unwrap_or(Value::Null);
        handle(&data)?;
    }
    Ok(true)
}
