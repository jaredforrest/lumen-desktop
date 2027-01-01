use super::*;
fn respond(
    mut stream: TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    attachment: Option<&str>,
) -> Result<()> {
    let mut headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some(name) = attachment {
        headers.push_str(&format!(
            "Content-Disposition: attachment; filename=\"fixture-{name}.bin\"\r\n"
        ));
    }
    headers.push_str("\r\n");
    stream.write_all(headers.as_bytes())?;
    stream.write_all(body)?;
    Ok(())
}
fn read_request(stream: &mut TcpStream) -> Result<String> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut request = Vec::new();
    let mut chunk = [0; 1024];
    while !request.windows(4).any(|v| v == b"\r\n\r\n") && request.len() < 16384 {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..n]);
    }
    Ok(String::from_utf8_lossy(&request).into_owned())
}

fn loopback_path(input: &str, port: u16) -> Option<&str> {
    let mut lines = input.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let uri = parts.next().unwrap_or("");
    let host = lines
        .find_map(|line| {
            line.split_once(':')
                .filter(|(name, _)| name.eq_ignore_ascii_case("Host"))
                .map(|(_, value)| value.trim())
        })
        .unwrap_or("");
    if method != "GET" || host != format!("127.0.0.1:{port}") {
        return None;
    }
    uri.split(['?', '#']).next()
}

pub(super) fn handle(
    mut stream: TcpStream,
    port: u16,
    requests: Arc<Mutex<Vec<Value>>>,
    stopping: Arc<AtomicBool>,
    (fixed, cancel): (Gate, Gate),
) -> Result<()> {
    let input = read_request(&mut stream)?;
    let Some(path) = loopback_path(&input, port) else {
        return respond(
            stream,
            "400 Bad Request",
            "text/plain",
            b"Synthetic loopback origin required",
            None,
        );
    };
    if path == "/" || path == "/page" {
        return respond(stream, "200 OK", "text/html; charset=utf-8", PAGE, None);
    }
    let (name, gate) = match path {
        "/download/fixed" => ("fixed", fixed),
        "/download/cancel" => ("cancel", cancel),
        _ => return respond(stream, "404 Not Found", "text/plain", b"Not found", None),
    };
    download(stream, name, gate, requests, stopping)
}

fn download(
    mut stream: TcpStream,
    name: &str,
    gate: Gate,
    requests: Arc<Mutex<Vec<Value>>>,
    stopping: Arc<AtomicBool>,
) -> Result<()> {
    let content = payload();
    let index = {
        let mut entries = requests.lock().unwrap();
        entries.push(json!({"name":name,"sent":0,"complete":false,"disconnected":false}));
        entries.len() - 1
    };
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; \
            filename=\"fixture-{name}.bin\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        content.len()
    );
    let write_result = (|| -> Result<()> {
        stream.write_all(header.as_bytes())?;
        stream.write_all(&content[..65536])?;
        stream.flush()?;
        requests.lock().unwrap()[index]["sent"] = json!(65536);
        gate.wait(&stopping);
        if stopping.load(Ordering::SeqCst) {
            return Ok(());
        }
        for chunk in content[65536..].chunks(65536) {
            stream.write_all(chunk)?;
            stream.flush()?;
            let mut entries = requests.lock().unwrap();
            let sent = entries[index]["sent"].as_u64().unwrap_or(0) + chunk.len() as u64;
            entries[index]["sent"] = json!(sent);
            drop(entries);
            if name == "cancel" {
                thread::sleep(Duration::from_millis(10));
            }
        }
        requests.lock().unwrap()[index]["complete"] = json!(true);
        Ok(())
    })();
    if write_result.is_err() {
        requests.lock().unwrap()[index]["disconnected"] = json!(true);
    }
    write_result
}
