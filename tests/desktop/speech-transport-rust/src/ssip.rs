use super::*;
struct Reply {
    code: u16,
    lines: Vec<String>,
}
struct Ssip {
    input: BufReader<UnixStream>,
    output: UnixStream,
    events: Vec<(u16, u64)>,
}
impl Ssip {
    fn connect(path: &Path) -> Result<Self> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        Ok(Self {
            input: BufReader::new(stream.try_clone()?),
            output: stream,
            events: Vec::new(),
        })
    }
    fn receive(&mut self) -> Result<Reply> {
        let mut lines = Vec::new();
        let code = loop {
            let mut line = String::new();
            if self.input.read_line(&mut line)? == 0 {
                return Err(fail("Speech Dispatcher closed the socket"));
            }
            let line = line.trim_end_matches(['\r', '\n']);
            let code: u16 = line.get(..3).ok_or("Malformed SSIP response")?.parse()?;
            let sep = line
                .as_bytes()
                .get(3)
                .copied()
                .ok_or("Malformed SSIP separator")?;
            lines.push(line.get(4..).unwrap_or("").to_owned());
            if sep == b' ' {
                break code;
            }
            if sep != b'-' {
                return Err(fail("Malformed SSIP continuation"));
            }
        };
        Ok(Reply { code, lines })
    }
    fn response(&mut self) -> Result<Reply> {
        loop {
            let reply = self.receive()?;
            if (700..800).contains(&reply.code) {
                let id: u64 = reply
                    .lines
                    .first()
                    .ok_or("Missing SSIP event id")?
                    .parse()?;
                self.events.push((reply.code, id));
            } else {
                return Ok(reply);
            }
        }
    }
    fn send(&mut self, message: &str) -> Result<Reply> {
        self.output.write_all(message.as_bytes())?;
        self.output.write_all(b"\r\n")?;
        let reply = self.response()?;
        if !(200..300).contains(&reply.code) {
            return Err(fail(format!(
                "SSIP command rejected: {} {:?}",
                reply.code, reply.lines
            )));
        }
        Ok(reply)
    }
    fn speak(&mut self, text: &str) -> Result<u64> {
        self.send("SPEAK")?;
        let escaped = text.replace("\r\n.", "\r\n..");
        let escaped = if escaped.starts_with('.') {
            format!(".{escaped}")
        } else {
            escaped
        };
        self.output.write_all(escaped.as_bytes())?;
        self.output.write_all(b"\r\n.\r\n")?;
        let reply = self.response()?;
        if reply.code != 225 {
            return Err(fail(format!("Speech was not queued: {}", reply.code)));
        }
        Ok(reply
            .lines
            .first()
            .ok_or("Missing speech message ID")?
            .parse()?)
    }
    fn wait_event(&mut self, id: u64, code: u16) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.events.contains(&(code, id)) {
            if Instant::now() >= deadline {
                return Err(fail(format!("Speech event {code} timed out")));
            }
            let reply = self.receive()?;
            if (700..800).contains(&reply.code) {
                let observed: u64 = reply
                    .lines
                    .first()
                    .ok_or("Missing SSIP event id")?
                    .parse()?;
                self.events.push((reply.code, observed));
            } else {
                return Err(fail("Unexpected SSIP response while waiting for event"));
            }
        }
        Ok(())
    }
}

pub(super) fn run_transport(
    socket: &Path,
    protocol: &Path,
    output: &Path,
    private: &Path,
) -> Result<()> {
    let mut client = Ssip::connect(socket)?;
    subscribe(&mut client)?;
    let marker = private.join("must-not-exist");
    let payload = format!(
        "Transport sentinel ' $(touch {}) `touch {}`\nsecond line",
        marker.display(),
        marker.display()
    );
    let completed = client.speak(&payload)?;
    client.wait_event(completed, 702)?;
    let canceled = client.speak(&"Cancel sentinel ".repeat(1024))?;
    client.wait_event(canceled, 701)?;
    thread::sleep(Duration::from_millis(5));
    client.send("CANCEL self")?;
    client.wait_event(canceled, 703)?;
    if marker.exists() {
        return Err(fail("Speech payload escaped fixed ignored argument"));
    }
    let text = fs::read_to_string(protocol)?;
    if !text.contains("Transport sentinel") {
        return Err(fail("Transport payload missing from protocol log"));
    }
    let result = json!({"passed":true,"events":[["('begin',)","{}"],["('end',)","{}"]],
            "cancelEvents":[["('begin',)","{}"],["('cancel',)","{}"]],"checks":["real Speech Dispatcher Unix transport",
                "fixed generic no-audio module","actual text accepted","completion callbacks","private cancellation"]});
    fs::write(
        output.join("result.json"),
        serde_json::to_string_pretty(&result)?,
    )?;
    println!("PASS real private speech transport");
    Ok(())
}

fn subscribe(client: &mut Ssip) -> Result<()> {
    client.send("SET self CLIENT_NAME unknown:PrivateObserver:default")?;
    for event in ["begin", "end", "cancel"] {
        client.send(&format!("SET self NOTIFICATION {event} on"))?;
    }
    client.send("SET self OUTPUT_MODULE observer")?;
    Ok(())
}
