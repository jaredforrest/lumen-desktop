use super::*;
impl Provider {
    pub(super) fn rpc(&mut self, method: &str, params: Value, budget: usize) -> Result<Value> {
        self.serial += 1;
        let bytes = serde_json::to_vec(
            &json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params}),
        )?;
        // Requests can contain the explicit large synthetic capacity document. Poll writes as
        // well as reads, so an unresponsive provider cannot block the fixture on a full pipe.
        let deadline = Instant::now() + Duration::from_secs(10);
        self.send(bytes, deadline)?;
        self.receive(deadline, budget)
    }
    fn send(&mut self, bytes: Vec<u8>, deadline: Instant) -> Result<()> {
        let input = self.child.stdin.as_mut().ok_or("Provider input closed")?;
        let fd = input.as_raw_fd();
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        ensure(
            flags >= 0 && unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } >= 0,
            "Nonblocking provider input unavailable",
        )?;
        let mut frame = bytes;
        frame.push(b'\n');
        let mut offset = 0;
        while offset < frame.len() {
            wait_fd(fd, libc::POLLOUT, deadline)?;
            match input.write(&frame[offset..]) {
                Ok(0) => return Err(error("Provider input closed")),
                Ok(n) => offset += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
    fn receive(&mut self, deadline: Instant, budget: usize) -> Result<Value> {
        let output = self.child.stdout.as_mut().ok_or("Provider output closed")?;
        let mut response = Vec::new();
        loop {
            wait_fd(output.as_raw_fd(), libc::POLLIN, deadline)?;
            let mut chunk = [0u8; 65536];
            let size = output.read(&mut chunk)?;
            ensure(size > 0, "Provider exited before response")?;
            ensure(
                response.len() + size <= budget,
                "Provider response exceeds scoped budget",
            )?;
            response.extend_from_slice(&chunk[..size]);
            if response.last() == Some(&b'\n') {
                break;
            }
        }
        let reply: Value =
            serde_json::from_slice(&response).map_err(|_| error("Malformed provider response"))?;
        ensure(
            reply["jsonrpc"] == "2.0" && reply["id"] == self.serial && reply.get("error").is_none(),
            "Unexpected provider response envelope",
        )?;
        Ok(reply["result"].clone())
    }
}
fn wait_fd(fd: i32, events: i16, deadline: Instant) -> Result<()> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    ensure(!remaining.is_zero(), "Bounded provider response deadline")?;
    let mut poll = libc::pollfd {
        fd,
        events,
        revents: 0,
    };
    let result = unsafe {
        libc::poll(
            &mut poll,
            1,
            remaining.as_millis().min(i32::MAX as u128) as i32,
        )
    };
    ensure(result > 0, "Bounded provider pipe deadline")?;
    Ok(())
}
