use super::*;

fn body(response: &[u8]) -> Result<(u16, Vec<u8>)> {
    let index = response
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .ok_or("HTTP response headers missing")?;
    let headers = std::str::from_utf8(&response[..index])?;
    let status = headers
        .split_whitespace()
        .nth(1)
        .ok_or("HTTP status missing")?
        .parse()?;
    let bytes = &response[index + 4..];
    if headers
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut decoded = Vec::new();
        let mut rest = bytes;
        loop {
            let end = rest
                .windows(2)
                .position(|part| part == b"\r\n")
                .ok_or("Chunk length missing")?;
            let line = std::str::from_utf8(&rest[..end])?
                .split(';')
                .next()
                .ok_or("Chunk size missing")?;
            let length = usize::from_str_radix(line, 16)?;
            rest = &rest[end + 2..];
            if length == 0 {
                break;
            }
            if length > 8 * 1024 * 1024 || rest.len() < length + 2 {
                return Err(fail("Invalid chunked response"));
            }
            decoded.extend_from_slice(&rest[..length]);
            rest = &rest[length + 2..];
        }
        Ok((status, decoded))
    } else {
        Ok((status, bytes.to_vec()))
    }
}
pub(super) fn http(
    config: Arc<ClientConfig>,
    method: &str,
    path: &str,
    payload: Option<&[u8]>,
) -> Result<(u16, Vec<u8>)> {
    let mut stream = connect(config)?;
    let data = payload.unwrap_or_default();
    let header = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:8237\r\nConnection: close\r\nContent-Type: \
            application/json\r\nContent-Length: {}\r\n\r\n",
        data.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(data)?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response)?;
    body(&response)
}
pub(super) fn provision(
    tls: Arc<ClientConfig>,
    email: &str,
    guard: &mut ArtifactSecrets,
) -> Result<String> {
    let provision =
        json!({"email":email,"name":"Disposable fixture","receiveMarketingEmails":false})
            .to_string();
    let (status, payload) = http(
        Arc::clone(&tls),
        "POST",
        "/identity/accounts/register/send-verification-email",
        Some(provision.as_bytes()),
    )?;
    if status >= 400 {
        return Err(fail("Private signup token provisioning failed"));
    }
    let token = std::str::from_utf8(&payload)?.trim();
    let token = if token.starts_with('"') {
        serde_json::from_str::<String>(token)?
    } else {
        token.to_owned()
    };
    if token.is_empty() {
        return Err(fail("Disposable registration token missing"));
    }
    guard.add(token.clone())?;
    let (status, config) = http(Arc::clone(&tls), "GET", "/api/config", None)?;
    if status != 200 || !serde_json::from_slice::<Value>(&config)?.is_object() {
        return Err(fail("Private vault config missing"));
    }
    Ok(token)
}
