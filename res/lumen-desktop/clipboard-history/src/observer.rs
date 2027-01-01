use super::{
    AsRawFd, AtomicBool, Child, Command, Duration, History, Instant, MAX_BYTES, Ordering, Read,
    Result, Stdio, Value, json, process_identity,
};
static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

fn terminate(child: &mut Child) {
    if child.try_wait().ok().flatten().is_some() {
        return;
    }
    unsafe {
        libc::kill(child.id() as i32, libc::SIGTERM);
    }
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        if child.try_wait().ok().flatten().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub(super) fn watch(store: &History) -> Result<Option<Value>> {
    if !store.enabled() {
        store.prune()?;
        return Ok(None);
    }
    STOP.store(false, Ordering::SeqCst);
    unsafe {
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
    }
    let executable = std::env::var_os("LUMEN_CLIPBOARD_OBSERVER")
        .unwrap_or_else(|| "lumen-clipboard-observer".into());
    let mut child = Command::new(executable)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    let owner =
        process_identity(std::process::id()).ok_or("Clipboard process identity unavailable")?;
    let observer = process_identity(child.id()).ok_or("Clipboard process identity unavailable")?;
    let epoch = store.barrier()?["epoch"]
        .as_str()
        .ok_or("Invalid clear barrier")?
        .to_owned();

    let result = observe(store, &mut child, &owner, &observer, &epoch);
    terminate(&mut child);
    let _ = store.retire_observer(&owner);
    if !store.enabled() {
        let _ = store.prune();
    }
    result.map(|()| None)
}

fn observe(
    store: &History,
    child: &mut Child,
    owner: &Value,
    observer: &Value,
    epoch: &str,
) -> Result<()> {
    store.publish_observer(owner, observer, false, epoch)?;
    let mut output = child
        .stdout
        .take()
        .ok_or("Clipboard observer unavailable")?;
    let fd = output.as_raw_fd();
    nonblocking(fd)?;
    let mut frames = Frames::default();
    let deadline = Instant::now() + Duration::from_secs(3);
    while !STOP.load(Ordering::SeqCst)
        && child
            .try_wait()
            .map_err(|error| error.to_string())?
            .is_none()
        && store.enabled()
    {
        store.prune()?;
        if !frames.ready && Instant::now() > deadline {
            return Err("Clipboard observer unavailable".into());
        }

        if !read_chunk(fd, &mut output, &mut frames.received)? {
            break;
        }
        process_frames(store, owner, observer, epoch, &mut frames)?;
    }
    if store.enabled() && !STOP.load(Ordering::SeqCst) {
        return Err("Clipboard observer stopped".into());
    }
    Ok(())
}
fn read_chunk(fd: i32, output: &mut impl Read, received: &mut Vec<u8>) -> Result<bool> {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let available = unsafe { libc::poll(&mut poll, 1, 500) };
    if available < 0 {
        if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            return Ok(true);
        }
        return Err("Clipboard observer unavailable".into());
    }
    if available == 0 {
        return Ok(true);
    }
    let mut chunk = [0_u8; 65_536];
    let count = match output.read(&mut chunk) {
        Ok(0) => return Ok(false),
        Ok(count) => count,
        Err(error)
            if error.kind() == std::io::ErrorKind::WouldBlock
                || error.kind() == std::io::ErrorKind::Interrupted =>
        {
            return Ok(true);
        }
        Err(_) => return Err("Clipboard observer unavailable".into()),
    };
    received.extend_from_slice(&chunk[..count]);
    if received.len() > 2 * (MAX_BYTES + 8) {
        return Err("Invalid clipboard transport".into());
    }

    Ok(true)
}
fn frame_size(received: &[u8], ready: bool) -> Result<(u8, usize)> {
    let kind = received[0];
    let size = u32::from_be_bytes(
        received[1..5]
            .try_into()
            .map_err(|_| "Invalid clipboard transport")?,
    ) as usize;
    if size > MAX_BYTES + 8
        || !matches!(kind, 1 | 2)
        || kind == 1 && (ready || size != 0)
        || kind == 2 && (!ready || size < 8)
    {
        return Err("Invalid clipboard transport".into());
    }
    Ok((kind, size))
}
#[derive(Default)]
struct Frames {
    ready: bool,
    received: Vec<u8>,
}
fn process_frames(
    store: &History,
    owner: &Value,
    observer: &Value,
    epoch: &str,
    Frames { ready, received }: &mut Frames,
) -> Result<()> {
    while received.len() >= 5 {
        let (kind, size) = frame_size(received, *ready)?;
        if received.len() < 5 + size {
            break;
        }
        let payload = received[5..5 + size].to_vec();
        received.drain(..5 + size);
        if kind == 1 {
            *ready = true;
            store.publish_observer(owner, observer, true, epoch)?;
            println!("{}", json!({"watching":true}));
        } else {
            let stamp = u64::from_be_bytes(
                payload[..8]
                    .try_into()
                    .map_err(|_| "Invalid clipboard transport")?,
            ) as f64
                / 1_000_000_000.0;
            let Ok(text) = std::str::from_utf8(&payload[8..]) else {
                continue;
            };
            println!(
                "{}",
                store.ingest(Some(text), false, Some(stamp), Some(epoch))?
            );
        }
    }
    Ok(())
}

fn nonblocking(fd: i32) -> Result<()> {
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } != 0 {
        return Err("Clipboard observer unavailable".into());
    }
    Ok(())
}
