use super::{MAX_BYTES, Read, Result};

pub(super) fn read_chunk(fd: i32, output: &mut impl Read, received: &mut Vec<u8>) -> Result<bool> {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one initialized pollfd is writable for the whole wait.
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
pub(super) fn nonblocking(fd: i32) -> Result<()> {
    // SAFETY: the observer pipe remains owned by the reader. F_GETFL takes no extra argument.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    // SAFETY: F_SETFL takes integer flags, preserving the flags obtained for the same pipe.
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } != 0 {
        return Err("Clipboard observer unavailable".into());
    }
    Ok(())
}
