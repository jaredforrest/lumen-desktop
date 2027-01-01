//! Bounded NUL framed CDP diagnostics over inherited process pipes.
use crate::{Result, fail};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_QUEUED_EVENTS: usize = 2000;
pub const MAX_EVENT_BYTES: usize = 16 * 1024 * 1024;

mod transport;
pub use transport::PipeTransport;

fn ready(fd: i32, flags: i16, deadline: Instant) -> Result<()> {
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(fail("Diagnostic pipe deadline reached"));
        }
        let mut poll = libc::pollfd {
            fd,
            events: flags,
            revents: 0,
        };
        // SAFETY: The initialized pollfd remains exclusively borrowed through poll.
        let result = unsafe {
            libc::poll(
                &mut poll,
                1,
                remaining.as_millis().min(i32::MAX as u128) as i32,
            )
        };
        if result > 0 {
            return Ok(());
        }
        if result == 0 {
            return Err(fail("Diagnostic pipe deadline reached"));
        }
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::Interrupted {
            return Err(error.into());
        }
    }
}
pub struct Frames {
    read: File,
    write: File,
    sequence: u64,
    buffer: Vec<u8>,
    pub events: Vec<Value>,
    event_bytes: usize,
}
impl Frames {
    pub fn new(read: File, write: File) -> Self {
        Self {
            read,
            write,
            sequence: 0,
            buffer: Vec::new(),
            events: Vec::new(),
            event_bytes: 0,
        }
    }
    fn send(&mut self, value: &Value, deadline: Instant) -> Result<()> {
        let mut payload = serde_json::to_vec(value)?;
        payload.push(0);
        if payload.len() > MAX_FRAME_BYTES {
            return Err(fail("Diagnostic request exceeds frame budget"));
        }
        while !payload.is_empty() {
            ready(self.write.as_raw_fd(), libc::POLLOUT, deadline)?;
            match self.write.write(&payload) {
                Ok(0) => return Err(fail("Diagnostic command pipe closed")),
                Ok(n) => {
                    payload.drain(..n);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
    fn receive(&mut self, deadline: Instant) -> Result<Value> {
        loop {
            if let Some(i) = self.buffer.iter().position(|v| *v == 0) {
                let frame: Vec<_> = self.buffer.drain(..=i).collect();
                let value: Value = serde_json::from_slice(&frame[..frame.len() - 1])?;
                if !value.is_object() {
                    return Err(fail("Diagnostic response is not an object"));
                }
                return Ok(value);
            }
            ready(self.read.as_raw_fd(), libc::POLLIN, deadline)?;
            let mut chunk = [0; 65536];
            match self.read.read(&mut chunk) {
                Ok(0) => return Err(fail("Application diagnostic pipe closed")),
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            };
            if self.buffer.len() > MAX_FRAME_BYTES {
                return Err(fail("Diagnostic response exceeds frame budget"));
            }
        }
    }
    pub fn request(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
        timeout: Duration,
    ) -> Result<Value> {
        self.sequence += 1;
        let id = self.sequence;
        let deadline = Instant::now() + timeout;
        let mut value = json!({"id":id,"method":method,"params":params});
        if let Some(session) = session {
            value["sessionId"] = json!(session);
        }
        self.send(&value, deadline)?;
        loop {
            let response = self.receive(deadline)?;
            if response.get("id").is_none() {
                self.event_bytes += serde_json::to_vec(&response)?.len();
                if self.events.len() >= MAX_QUEUED_EVENTS || self.event_bytes > MAX_EVENT_BYTES {
                    return Err(fail("Diagnostic event queue exceeds its budget"));
                }
                self.events.push(response);
                continue;
            }
            if response["id"] != id {
                return Err(fail("Unexpected diagnostic response identity"));
            }
            if !response["error"].is_null() {
                return Err(fail(response["error"].to_string()));
            }
            return Ok(response.get("result").cloned().unwrap_or(json!({})));
        }
    }
}
