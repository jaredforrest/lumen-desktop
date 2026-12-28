use crate::{Result, fail};
use std::io::Read;

const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_HEADERS: usize = 64 * 1024;

pub(super) fn read_request(stream: &mut impl Read) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let end = loop {
        if let Some(index) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
            break index + 4;
        }
        if bytes.len() >= MAX_HEADERS {
            return Err(fail("Disposable HTTP header budget exceeded"));
        }
        let mut chunk = [0; 4096];
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Err(fail("Disposable HTTP peer closed"));
        }
        bytes.extend_from_slice(&chunk[..n]);
    };
    let headers = std::str::from_utf8(&bytes[..end])?;
    let (mut request, length) = forwarded_headers(headers)?;
    let mut body = bytes[end..].to_vec();
    if body.len() > length {
        body.truncate(length);
    }
    while body.len() < length {
        let mut chunk = [0; 8192];
        let remaining = 8192_usize.min(length - body.len());
        let n = stream.read(&mut chunk[..remaining])?;
        if n == 0 {
            return Err(fail("Incomplete disposable HTTP request body"));
        }
        body.extend_from_slice(&chunk[..n]);
    }
    request.extend(body);
    Ok(request)
}

fn validate_request_line(request: &str) -> Result<()> {
    let parts = request.split_whitespace().collect::<Vec<_>>();
    if parts.len() != 3
        || !parts[1].starts_with('/')
        || parts[1].starts_with("//")
        || !parts[2].starts_with("HTTP/1.")
    {
        return Err(fail("Invalid disposable HTTP request"));
    }
    Ok(())
}

fn forwarded_headers(headers: &str) -> Result<(Vec<u8>, usize)> {
    let mut lines = headers.split("\r\n");
    let request = lines.next().ok_or("Request line missing")?;
    validate_request_line(request)?;
    let mut length = 0;
    let mut has_length = false;
    let mut forwarded = format!("{request}\r\n");
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line.split_once(':').ok_or("Malformed disposable header")?;
        let name_lower = name.trim().to_ascii_lowercase();
        if name_lower == "transfer-encoding" {
            return Err(fail("Chunked fixture request refused"));
        }
        if name_lower == "content-length" {
            if has_length {
                return Err(fail("Duplicate request length"));
            }
            length = value.trim().parse::<usize>()?;
            has_length = true;
            if length > MAX_BODY {
                return Err(fail("Disposable request body budget exceeded"));
            }
        }
        if ![
            "connection",
            "keep-alive",
            "proxy-authenticate",
            "proxy-authorization",
            "te",
            "trailer",
            "upgrade",
        ]
        .contains(&name_lower.as_str())
        {
            forwarded.push_str(line);
            forwarded.push_str("\r\n");
        }
    }
    forwarded.push_str("Connection: close\r\n\r\n");
    Ok((forwarded.into_bytes(), length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwards_only_declared_body_and_closes_connection() {
        let mut input = &b"POST /save HTTP/1.1\r\nConnection: keep-alive\r\nContent-Length: 3\r\n\r\nabcdiscard"[..];
        let output = read_request(&mut input).unwrap();
        assert_eq!(
            output,
            b"POST /save HTTP/1.1\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc"
        );
    }

    #[test]
    fn enforces_body_contract() {
        for headers in [
            "Content-Length: 1",
            "Content-Length: 0\r\nContent-Length: 0",
            "Transfer-Encoding: chunked",
        ] {
            let input = format!("POST /save HTTP/1.1\r\n{headers}\r\n\r\n");
            assert!(read_request(&mut input.as_bytes()).is_err());
        }
    }
}
