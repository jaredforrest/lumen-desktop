use super::*;
impl Subscriber {
    pub(super) fn new(socket: &Path) -> Result<Self> {
        let stream = subscribe_ticks(socket)?;
        Ok(Self {
            stream,
            buffer: Vec::new(),
            events: Vec::new(),
        })
    }
    pub(super) fn collect(&mut self, duration: Duration) -> Result<()> {
        let deadline = Instant::now() + duration;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            self.stream.set_read_timeout(Some(remaining))?;
            let mut chunk = [0u8; 65536];
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err(fail("Sway event subscriber disconnected")),
                Ok(length) => self.buffer.extend_from_slice(&chunk[..length]),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                    ) =>
                {
                    break;
                }
                Err(error) => return Err(error.into()),
            }
            self.decode()?;
        }
        Ok(())
    }
    pub(super) fn latest(&self) -> Result<&Value> {
        self.events.last().ok_or_else(|| fail("No corner event"))
    }
}

impl Subscriber {
    fn decode(&mut self) -> Result<()> {
        while self.buffer.len() >= 14 {
            require(&self.buffer[..6] == b"i3-ipc", "Invalid Sway event framing")?;
            let length = u32::from_ne_bytes(self.buffer[6..10].try_into()?) as usize;
            let kind = u32::from_ne_bytes(self.buffer[10..14].try_into()?);
            require(length <= 1_048_576, "Oversized Sway event")?;
            if self.buffer.len() < 14 + length {
                break;
            }
            let body = self.buffer[14..14 + length].to_vec();
            self.buffer.drain(..14 + length);
            if kind == ((1u32 << 31) | 7) {
                self.payload(&body)?;
            }
        }
        Ok(())
    }
}
impl Subscriber {
    fn payload(&mut self, body: &[u8]) -> Result<()> {
        let wrapper: Value = serde_json::from_slice(body)?;
        if let Some(payload) = wrapper["payload"].as_str() {
            if let Ok(event) = serde_json::from_str::<Value>(payload) {
                if event["kind"] == "lumen-corner" {
                    self.events.push(event);
                }
            }
        }
        Ok(())
    }
}

fn subscribe_ticks(socket: &Path) -> Result<UnixStream> {
    let mut stream = UnixStream::connect(socket)?;
    let payload = br#"["tick"]"#;
    let mut frame = b"i3-ipc".to_vec();
    frame.extend_from_slice(&(payload.len() as u32).to_ne_bytes());
    frame.extend_from_slice(&2u32.to_ne_bytes());
    frame.extend_from_slice(payload);
    stream.write_all(&frame)?;
    Ok(stream)
}
