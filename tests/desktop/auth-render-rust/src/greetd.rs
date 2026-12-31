use super::*;

pub(super) fn serve_greetd(listener: UnixListener, requests: Arc<Mutex<Vec<Value>>>) -> Result<()> {
    let (mut stream, _) = listener.accept()?;
    let mut count = 0;
    loop {
        let mut length = [0u8; 4];
        if let Err(error) = stream.read_exact(&mut length) {
            if error.kind() == std::io::ErrorKind::UnexpectedEof {
                break;
            }
            return Err(error.into());
        }
        let size = u32::from_le_bytes(length) as usize;
        require(size < 1024 * 1024, "Greetd frame too large")?;
        let mut data = vec![0u8; size];
        stream.read_exact(&mut data)?;
        let request: Value = serde_json::from_slice(&data)?;
        let kind = request["type"]
            .as_str()
            .ok_or("Greetd request has no type")?;
        requests
            .lock()
            .unwrap()
            .push(json!({"type":kind,"cmd":request.get("cmd")}));
        let reply = match kind {
            "create_session" => {
                count += 1;
                json!({"type":"auth_message","auth_message_type":if count==1 {"visible"}
                        else {"secret"},"auth_message":"Fixture challenge:"})
            }
            "post_auth_message_response" if request["response"] == "fixture-password" => {
                json!({"type":"success"})
            }
            "post_auth_message_response" => {
                json!({"type":"error","error_type":"auth_error","description":"Incorrect password"})
            }
            _ => json!({"type":"success"}),
        };
        let bytes = serde_json::to_vec(&reply)?;
        stream.write_all(&(bytes.len() as u32).to_le_bytes())?;
        stream.write_all(&bytes)?;
    }
    Ok(())
}

pub(super) fn mock_greetd(
    options: &Options,
    f: &mut Fixture,
) -> Result<(Arc<Mutex<Vec<Value>>>, thread::JoinHandle<Result<()>>)> {
    let listener = UnixListener::bind(f.runtime.join("greetd.sock"))?;
    let requests = Arc::new(Mutex::new(Vec::<Value>::new()));
    let server_requests = Arc::clone(&requests);
    let server = thread::spawn(move || serve_greetd(listener, server_requests));
    f.env
        .insert("GREETD_SOCK".into(), path(&f.runtime.join("greetd.sock")));
    f.env.remove("LUMEN_AUTH_STARTUP_TIMING");
    if options.startup_timing {
        f.env.insert("LUMEN_AUTH_STARTUP_TIMING".into(), "1".into());
    }
    Ok((requests, server))
}
