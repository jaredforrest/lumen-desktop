use super::{Client, Observer, Offer};
use std::{
    io::{self, Read, Write},
    os::fd::{AsFd, AsRawFd},
};
use wayland_client::{EventQueue, backend::WaylandError};

const LIMIT: usize = 256 * 1024;
const TIMEOUT: u64 = 3_000_000_000;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn boot_ns() -> io::Result<u64> {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: writable timespec, valid Linux boot clock.
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64)
}
pub(super) struct Transfer {
    proxy: Offer,
    reader: io::PipeReader,
    captured: u64,
    data: Vec<u8>,
}
impl Drop for Transfer {
    fn drop(&mut self) {
        self.proxy.destroy();
        for byte in &mut self.data {
            // SAFETY: uniquely owned bytes, erase retained clipboard text before release.
            unsafe {
                std::ptr::write_volatile(byte, 0);
            }
        }
    }
}
impl Transfer {
    pub(super) fn receive(proxy: Offer, mime: &str) -> io::Result<Self> {
        let (reader, writer) = io::pipe()?;
        // SAFETY: reader remains owned and open for this call.
        if unsafe { libc::fcntl(reader.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let captured = boot_ns()?;
        proxy.receive(mime.into(), writer.as_fd());
        Ok(Self {
            proxy,
            reader,
            captured,
            data: Vec::with_capacity(LIMIT),
        })
    }
    fn drain(&mut self) -> io::Result<bool> {
        let mut buf = [0; 65536];
        loop {
            match self.reader.read(&mut buf) {
                Ok(0) => {
                    if !self.data.is_empty() {
                        write_frame(&mut io::stdout().lock(), self.captured, &self.data)?;
                    }
                    return Ok(true);
                }
                Ok(n) if self.data.len() + n <= LIMIT => self.data.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(false),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                _ => return Ok(true),
            }
        }
    }
}
fn write_frame(out: &mut impl Write, captured: u64, data: &[u8]) -> io::Result<()> {
    out.write_all(&[2])?;
    out.write_all(&((data.len() + 8) as u32).to_be_bytes())?;
    out.write_all(&captured.to_be_bytes())?;
    out.write_all(data)?;
    out.flush()
}
fn poll(fd: i32, events: i16, pending: Option<&Transfer>) -> io::Result<[i16; 2]> {
    let (input, timeout) = if let Some(t) = pending {
        let remaining = (t.captured + TIMEOUT).saturating_sub(boot_ns()?);
        (t.reader.as_raw_fd(), remaining.div_ceil(1_000_000) as i32)
    } else {
        (-1, -1)
    };
    let mut fds = [
        libc::pollfd {
            fd,
            events,
            revents: 0,
        },
        libc::pollfd {
            fd: input,
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    // SAFETY: exactly two initialized poll descriptors, valid until return.
    if unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok([fds[0].revents, fds[1].revents])
}
fn consume(state: &mut Observer, generation: u64, events: i16) -> io::Result<()> {
    if let Some(t) = state.pending.as_mut() {
        let expired = boot_ns()? >= t.captured + TIMEOUT;
        if expired || (generation == state.generation && events != 0 && t.drain()?) {
            state.pending = None;
        }
    }
    Ok(())
}
pub(super) fn observe(
    queue: &mut EventQueue<Client<Observer>>,
    state: &mut Client<Observer>,
) -> Result<()> {
    loop {
        queue.dispatch_pending(state)?;
        if state.0.done {
            return Ok(());
        }
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let events = match queue.flush() {
            Ok(()) => libc::POLLIN,
            Err(WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {
                libc::POLLIN | libc::POLLOUT
            }
            Err(e) => return Err(e.into()),
        };
        let generation = state.0.generation;
        let [display, input] = match poll(
            guard.connection_fd().as_raw_fd(),
            events,
            state.0.pending.as_ref(),
        ) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if display & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Ok(());
        }
        if display & libc::POLLIN != 0 {
            guard.read()?;
        } else {
            drop(guard);
        }
        // Process replacement selections before any readable, potentially stale transfer.
        queue.dispatch_pending(state)?;
        if state.0.done {
            return Ok(());
        }
        consume(&mut state.0, generation, input)?;
    }
}
#[test]
fn private_frame() {
    let mut out = Vec::new();
    write_frame(&mut out, 42, b"abc").unwrap();
    assert_eq!(out, b"\x02\0\0\0\x0b\0\0\0\0\0\0\0\x2aabc");
}
