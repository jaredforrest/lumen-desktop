use super::*;
fn defaults() -> Vec<Value> {
    vec![
        json!({"identifier":"1:1:Fixture_Keyboard","name":"Fixture Keyboard","type":"keyboard","repeat_rate":25,
                "repeat_delay":600}),
        json!({"identifier":"2:2:Fixture_Mouse","name":"Fixture Mouse","type":"pointer","scroll_factor":1.0,
                "libinput":{"accel_speed":0.0,"natural_scroll":"disabled","left_handed":"disabled"}}),
        json!({"identifier":"3:3:Fixture_Trackpad","name":"Fixture Trackpad","type":"touchpad","scroll_factor":1.0,
                "libinput":{"accel_speed":0.2,"natural_scroll":"enabled","left_handed":"disabled","tap":"disabled",
                    "dwt":"enabled"}}),
    ]
}

pub(super) struct Provider {
    devices: Arc<Mutex<Vec<Value>>>,
    stop: Arc<AtomicBool>,
    listener: Option<thread::JoinHandle<()>>,
}
impl Provider {
    pub(super) fn start(path: &Path) -> Result<Self> {
        let socket = UnixListener::bind(path)?;
        socket.set_nonblocking(true)?;
        let devices = Arc::new(Mutex::new(defaults()));
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::clone(&devices);
        let closing = Arc::clone(&stop);
        let listener = thread::spawn(move || {
            while !closing.load(Ordering::Relaxed) {
                match socket.accept() {
                    Ok((connection, _)) => {
                        let state = Arc::clone(&shared);
                        thread::spawn(move || {
                            let _ = serve(connection, state);
                        });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            devices,
            stop,
            listener: Some(listener),
        })
    }
    pub(super) fn snapshot(&self) -> Vec<Value> {
        self.devices.lock().unwrap().clone()
    }
}
impl Drop for Provider {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(listener) = self.listener.take() {
            let _ = listener.join();
        }
    }
}

fn receive(stream: &mut UnixStream, count: usize) -> std::io::Result<Vec<u8>> {
    let mut data = vec![0; count];
    stream.read_exact(&mut data)?;
    Ok(data)
}
fn packet(stream: &mut UnixStream, kind: u32, value: &Value) -> Result<()> {
    let body = serde_json::to_vec(value)?;
    stream.write_all(b"i3-ipc")?;
    stream.write_all(&(body.len() as u32).to_le_bytes())?;
    stream.write_all(&kind.to_le_bytes())?;
    stream.write_all(&body)?;
    Ok(())
}
fn serve(mut stream: UnixStream, devices: Arc<Mutex<Vec<Value>>>) -> Result<()> {
    loop {
        let header = match receive(&mut stream, 14) {
            Ok(value) => value,
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        let (kind, body) = payload(&mut stream, &header)?;
        let reply = match kind {
            100 => json!(devices.lock().unwrap().clone()),
            2 => {
                if serde_json::from_str::<Value>(&body)? != json!(["input"]) {
                    return Err(fail("Unexpected Sway event subscription"));
                }
                json!({"success":true})
            }
            0 => {
                apply(&body, &devices)?;
                json!([{"success":true}])
            }
            _ => return Err(fail("Unsupported private Sway IPC request")),
        };
        packet(&mut stream, kind, &reply)?;
    }
}

fn apply(body: &str, devices: &Mutex<Vec<Value>>) -> Result<()> {
    let tokens = shlex::split(&body).ok_or("Invalid input command quoting")?;
    if tokens.len() != 4
        || tokens[0] != "input"
        || ["*", "type:keyboard", "type:pointer", "type:touchpad"].contains(&tokens[1].as_str())
    {
        return Err(fail("Unsafe private input command"));
    }
    let mut state = devices.lock().unwrap();
    for device in state
        .iter_mut()
        .filter(|item| item["identifier"] == tokens[1])
    {
        let key = tokens[2].as_str();
        let value = &tokens[3];
        if ["repeat_rate", "repeat_delay"].contains(&key) {
            device[key] = json!(value.parse::<i64>()?);
        } else if key == "scroll_factor" {
            device[key] = json!(value.parse::<f64>()?);
        } else if key == "pointer_accel" {
            device["libinput"]["accel_speed"] = json!(value.parse::<f64>()?);
        } else {
            device["libinput"][key] = json!(value);
        }
    }
    Ok(())
}
fn payload(stream: &mut UnixStream, header: &[u8]) -> Result<(u32, String)> {
    if &header[..6] != b"i3-ipc" {
        return Err(fail("Invalid private Sway IPC magic"));
    }
    let length = u32::from_le_bytes(header[6..10].try_into()?) as usize;
    if length > 65536 {
        return Err(fail("Oversized private Sway IPC payload"));
    }
    let kind = u32::from_le_bytes(header[10..14].try_into()?);
    let body = String::from_utf8(receive(stream, length)?)?;
    Ok((kind, body))
}
