use super::*;

impl Subscriber {
    fn payload(&mut self, body: Vec<u8>) -> Result<()> {
        let wrapper: Value = serde_json::from_slice(&body)?;
        if let Some(payload) = wrapper["payload"].as_str() {
            if let Ok(event) = serde_json::from_str::<Value>(payload) {
                if event.get("lumen_drag_layout").is_some()
                    || event.get("lumen_drag_overview").is_some()
                {
                    self.events.push(event);
                }
            }
        }
        Ok(())
    }
}

impl Subscriber {
    fn parse(&mut self) -> Result<()> {
        while self.buffer.len() >= 14 {
            require(&self.buffer[..6] == b"i3-ipc", "Invalid Sway event framing")?;
            let size = u32::from_ne_bytes(self.buffer[6..10].try_into()?) as usize;
            let kind = u32::from_ne_bytes(self.buffer[10..14].try_into()?);
            require(size <= 1_048_576, "Oversized Sway event")?;
            if self.buffer.len() < 14 + size {
                break;
            }
            let body = self.buffer[14..14 + size].to_vec();
            self.buffer.drain(..14 + size);
            if kind == ((1u32 << 31) | 7) {
                self.payload(body)?;
            }
        }
        Ok(())
    }
}

impl Subscriber {
    pub(super) fn new(socket: &Path) -> Result<Self> {
        let mut stream = UnixStream::connect(socket)?;
        let payload = br#"["tick"]"#;
        let mut frame = b"i3-ipc".to_vec();
        frame.extend_from_slice(&(payload.len() as u32).to_ne_bytes());
        frame.extend_from_slice(&2u32.to_ne_bytes());
        frame.extend_from_slice(payload);
        stream.write_all(&frame)?;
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
            let mut chunk = [0u8; 65_536];
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err(fail("Sway event subscriber disconnected")),
                Ok(size) => self.buffer.extend_from_slice(&chunk[..size]),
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
            self.parse()?;
        }
        Ok(())
    }
    pub(super) fn phases(&self, from: usize) -> Vec<&str> {
        self.events[from..]
            .iter()
            .filter_map(|event| event["phase"].as_str())
            .collect()
    }
    pub(super) fn has(&self, from: usize, phase: &str) -> bool {
        self.phases(from).contains(&phase)
    }
    pub(super) fn preview(&self, from: usize) -> Result<Value> {
        self.events[from..]
            .iter()
            .find(|event| event["phase"] == "preview")
            .cloned()
            .ok_or_else(|| {
                fail(format!(
                    "Preview event missing from {}",
                    json!(self.events[from..])
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subscriber() -> Subscriber {
        Subscriber {
            stream: UnixStream::pair().unwrap().0,
            buffer: Vec::new(),
            events: Vec::new(),
        }
    }

    fn tick(event: &Value) -> Vec<u8> {
        let body = json!({"payload": event.to_string()}).to_string();
        let mut frame = b"i3-ipc".to_vec();
        frame.extend_from_slice(&(body.len() as u32).to_ne_bytes());
        frame.extend_from_slice(&((1u32 << 31) | 7).to_ne_bytes());
        frame.extend_from_slice(body.as_bytes());
        frame
    }

    #[test]
    fn partial_and_coalesced_ticks_retain_only_drag_events_in_order() {
        let mut sub = subscriber();
        let first = json!({"lumen_drag_layout": true});
        let second = json!({"lumen_drag_overview": true});
        let bytes = tick(&first);
        sub.buffer.extend_from_slice(&bytes[..15]);
        sub.parse().unwrap();
        assert_eq!(sub.buffer, &bytes[..15]);
        assert!(sub.events.is_empty());
        sub.buffer.extend_from_slice(&bytes[15..]);
        sub.buffer.extend(tick(&json!({"other": true})));
        sub.buffer.extend(tick(&second));
        sub.parse().unwrap();
        assert_eq!(sub.events, vec![first, second]);
        assert!(sub.buffer.is_empty());
    }

    #[test]
    fn invalid_header_and_oversized_payload_fail_before_waiting_for_more_bytes() {
        let mut sub = subscriber();
        sub.buffer = vec![0; 14];
        assert!(sub.parse().is_err());
        sub.buffer[..6].copy_from_slice(b"i3-ipc");
        sub.buffer[6..10].copy_from_slice(&1_048_577u32.to_ne_bytes());
        assert!(sub.parse().is_err());
    }
}
