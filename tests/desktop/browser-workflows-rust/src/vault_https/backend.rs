use crate::{Result, fail};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const MAX_RESPONSE: usize = 8 * 1024 * 1024;

pub(super) fn forward(request: &[u8]) -> Result<Vec<u8>> {
    let mut backend = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], 8238)),
        Duration::from_secs(2),
    )?;
    backend.set_read_timeout(Some(Duration::from_secs(10)))?;
    backend.set_write_timeout(Some(Duration::from_secs(5)))?;
    backend.write_all(request)?;
    let mut response = Vec::new();
    loop {
        let mut chunk = [0; 8192];
        let n = backend.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        response.extend_from_slice(&chunk[..n]);
        if response.len() > MAX_RESPONSE {
            return Err(fail("Disposable response budget exceeded"));
        }
    }
    let status_end = response
        .windows(2)
        .position(|part| part == b"\r\n")
        .ok_or("Backend status missing")?
        + 2;
    let mut public = Vec::with_capacity(response.len() + 96);
    public.extend_from_slice(&response[..status_end]);
    public
        .extend_from_slice(b"Strict-Transport-Security: max-age=31536000\r\nConnection: close\r\n");
    public.extend_from_slice(&response[status_end..]);
    Ok(public)
}
