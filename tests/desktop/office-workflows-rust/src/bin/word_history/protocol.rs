use super::*;
impl Provider {
    pub(super) fn rpc(&mut self, method: &str, params: Value, budget: usize) -> Result<Value> {
        self.serial += 1;
        let started = Instant::now();
        let command = params["arguments"]["command"]
            .as_str()
            .unwrap_or(method)
            .to_owned();
        let bytes = serde_json::to_vec(
            &json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params}),
        )?;
        // Requests can contain the explicit large synthetic capacity document. Poll writes as
        // well as reads, so an unresponsive provider cannot block the fixture on a full pipe.
        let deadline = Instant::now() + self.timeout;
        record_rpc(
            &self.trace,
            json!({"serial":self.serial,"command":command,"phase":"request","requestBytes":bytes.len(),
                    "responseBudget":budget,"deadlineSeconds":self.timeout.as_secs()}),
        )?;
        let sent = self.send(bytes, deadline, started, &command, budget)?;
        let response = self.receive(deadline, started, &command, budget)?;
        let reply: Value =
            serde_json::from_slice(&response).map_err(|_| error("Malformed provider response"))?;
        ensure(
            reply["jsonrpc"] == "2.0" && reply["id"] == self.serial && reply.get("error").is_none(),
            "Unexpected provider response envelope",
        )?;
        record_rpc(
            &self.trace,
            json!({"serial":self.serial,"command":command,"phase":"complete","requestBytes":sent,
                    "responseBytes":response.len(),"elapsedMs":started.elapsed().as_millis(),
                    "deadlineSeconds":self.timeout.as_secs()}),
        )?;
        Ok(reply["result"].clone())
    }
    fn send(
        &mut self,
        bytes: Vec<u8>,
        deadline: Instant,
        started: Instant,
        command: &str,
        budget: usize,
    ) -> Result<usize> {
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
            if let Err(failure) = wait_fd(fd, libc::POLLOUT, deadline) {
                record_rpc(
                    &self.trace,
                    json!({"serial":self.serial,"command":command,"phase":"request-failed","writtenBytes":offset,
                            "requestBytes":frame.len(),"elapsedMs":started.elapsed().as_millis()}),
                )?;
                return Err(error(format!(
                    "{failure}; {command} request wrote {offset}/{} bytes",
                    frame.len()
                )));
            }
            match input.write(&frame[offset..]) {
                Ok(0) => return Err(error("Provider input closed")),
                Ok(n) => offset += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
        record_rpc(
            &self.trace,
            json!({"serial":self.serial,"command":command,"phase":"response","requestBytes":frame.len(),
                    "responseBudget":budget,"elapsedMs":started.elapsed().as_millis(),
                    "deadlineSeconds":self.timeout.as_secs()}),
        )?;
        Ok(frame.len())
    }
    fn receive(
        &mut self,
        deadline: Instant,
        started: Instant,
        command: &str,
        budget: usize,
    ) -> Result<Vec<u8>> {
        let output = self.child.stdout.as_mut().ok_or("Provider output closed")?;
        let mut response = Vec::new();
        loop {
            if let Err(failure) = wait_fd(output.as_raw_fd(), libc::POLLIN, deadline) {
                record_rpc(
                    &self.trace,
                    json!({"serial":self.serial,"command":command,"phase":"response-failed",
                            "receivedBytes":response.len(),"elapsedMs":started.elapsed().as_millis()}),
                )?;
                return Err(error(format!(
                    "{failure}; {command} response received {} bytes",
                    response.len()
                )));
            }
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
        Ok(response)
    }
}
fn record_rpc(path: &Path, value: Value) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    serde_json::to_writer(&mut file, &value)?;
    file.write_all(b"\n")?;
    Ok(())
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
