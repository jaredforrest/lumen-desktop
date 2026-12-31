use super::*;

fn read_body(reader: &mut BufReader<TcpStream>) -> Result<String> {
    let mut depth = String::new();
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("Depth") {
                depth = value.trim().to_owned();
            }
            if key.eq_ignore_ascii_case("Content-Length") {
                content_length = value.trim().parse()?;
            }
        }
    }
    if content_length > 1024 * 1024 {
        return Err("DAV fixture body exceeded 1 MiB".into());
    }
    let mut body = vec![0; content_length];
    reader.read_exact(&mut body)?;
    Ok(depth)
}

fn respond(mut stream: TcpStream, method: String, depth: String) -> Result<()> {
    let (status, response, extras) = match method.as_str() {
        "OPTIONS" => (
            200,
            Vec::new(),
            "DAV: 1,2\r\nAllow: OPTIONS,HEAD,GET,PROPFIND\r\n",
        ),
        "HEAD" => (200, Vec::new(), ""),
        "GET" => (200, b"disposable fixture".to_vec(), ""),
        "PROPFIND" => (207, dav_body(&depth), "Content-Type: application/xml\r\n"),
        _ => (405, Vec::new(), ""),
    };
    let phrase = match status {
        200 => "OK",
        207 => "Multi-Status",
        _ => "Method Not Allowed",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {phrase}\r\nServer: LumenFixture\r\nConnection: close\r\nContent-Length: {}\r\n{extras}\r\n",
        response.len()
    )?;
    if method != "HEAD" {
        stream.write_all(&response)?;
    }
    Ok(())
}

fn dav_body(depth: &str) -> Vec<u8> {
    let mut xml = String::from("<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\">");
    let count = if depth == "0" { 0 } else { 120 };
    for index in 0..=count {
        let (name, directory) = if index == 0 {
            ("/".to_owned(), true)
        } else {
            (format!("/fixture-{:03}.txt", index - 1), false)
        };
        xml.push_str("<d:response><d:href>");
        xml.push_str(&name);
        xml.push_str("</d:href><d:propstat><d:prop><d:resourcetype>");
        if directory {
            xml.push_str("<d:collection/>");
        }
        xml.push_str("</d:resourcetype><d:getcontentlength>18</d:getcontentlength><d:getlastmodified>Mon, 19 Oct 2026 \
            10:00:00 GMT</d:getlastmodified></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>");
    }
    xml.push_str("</d:multistatus>");
    xml.into_bytes()
}
pub(super) fn handle(stream: TcpStream) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    if reader.read_line(&mut request)? == 0 {
        return Ok(());
    }
    let mut words = request.split_whitespace();
    let method = words.next().ok_or("Missing HTTP method")?.to_owned();
    let path = words.next().ok_or("Missing HTTP path")?.to_owned();
    let depth = read_body(&mut reader)?;
    if path.starts_with("/slow") {
        thread::sleep(Duration::from_secs(1));
    }
    respond(stream, method, depth)
}
