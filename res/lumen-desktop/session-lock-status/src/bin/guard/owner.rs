use super::{AsRawFd, FromRawFd, MetadataExt, OwnedFd, PathBuf, UnixStream, env, fs, io};
pub(super) struct Owner {
    pub(super) pid: i32,
    handle: OwnedFd,
    sockets: [(PathBuf, u64, u64); 2],
}
impl Owner {
    pub(super) fn connect() -> io::Result<Self> {
        let var = |key| {
            env::var_os(key)
                .map(PathBuf::from)
                .ok_or(io::ErrorKind::NotFound)
        };
        let paths = [
            var("SWAYSOCK")?,
            var("XDG_RUNTIME_DIR")?.join(var("WAYLAND_DISPLAY")?),
        ];
        let mut sockets = paths.map(|path| (path, 0, 0));
        let mut owner = None;
        for (path, dev, ino) in &mut sockets {
            let file = fs::symlink_metadata(&*path)?;
            *dev = file.dev();
            *ino = file.ino();
            let socket = UnixStream::connect(&*path)?;
            let cred = peer_credentials(&socket, &file)?;
            if let Some((pid, _)) = &owner {
                if *pid != cred.pid {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            } else {
                let mut fd = -1i32;
                let mut len = size_of_val(&fd) as libc::socklen_t;
                // SAFETY: Linux SO_PEERPIDFD returns a newly owned descriptor, immune to PID reuse.
                if unsafe {
                    libc::getsockopt(
                        socket.as_raw_fd(),
                        libc::SOL_SOCKET,
                        77,
                        (&raw mut fd).cast(),
                        &mut len,
                    )
                } != 0
                {
                    return Err(io::Error::last_os_error());
                }
                if fd < 0 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                // SAFETY: successful SO_PEERPIDFD transferred this new nonnegative fd to us.
                let handle = unsafe { OwnedFd::from_raw_fd(fd) };
                if len as usize != size_of_val(&fd) {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                owner = Some((cred.pid, handle));
            }
        }
        let (pid, handle) = owner.ok_or(io::ErrorKind::InvalidData)?;
        if fs::read_to_string(format!("/proc/{pid}/comm"))?.trim() != "sway" {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            pid,
            handle,
            sockets,
        })
    }
    pub(super) fn signal(&self, n: i32) -> bool {
        // SAFETY: no pointer arguments are dereferenced for a null siginfo.
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.handle.as_raw_fd(),
                n,
                std::ptr::null::<libc::siginfo_t>(),
                0u32,
            ) == 0
        }
    }
    pub(super) fn current(&self) -> bool {
        self.signal(0)
            && self.sockets.iter().all(|(path, d, i)| {
                fs::symlink_metadata(path).is_ok_and(|m| m.dev() == *d && m.ino() == *i)
            })
    }
}

fn peer_credentials(socket: &UnixStream, file: &fs::Metadata) -> io::Result<libc::ucred> {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = size_of_val(&cred) as libc::socklen_t;
    // SAFETY: the kernel writes at most the provided size into live storage.
    if unsafe {
        libc::getsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &mut size,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if size as usize != size_of_val(&cred) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: geteuid queries the effective guard UID without passing any pointers.
    if cred.pid <= 1 || cred.uid != unsafe { libc::geteuid() } || file.uid() != cred.uid {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(cred)
}
