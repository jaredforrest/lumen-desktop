use super::*;

pub(super) fn run(cert: &Path, key: &Path, records: &mut Vec<serde_json::Value>) -> Result<()> {
    stalled_handshake(cert, key, records)?;
    body_timeout(cert, key, records)?;
    interrupted_body(cert, key, records)
}

fn stalled_handshake(cert: &Path, key: &Path, records: &mut Vec<serde_json::Value>) -> Result<()> {
    let mut https = PrivateHttps::start(cert, key)?;
    let stalled = TcpStream::connect((Ipv4Addr::LOCALHOST, 8237))?;
    let _ = verified_request(cert)?;
    let started = Instant::now();
    https.close()?;
    if started.elapsed() >= Duration::from_secs(4) || https.worker_count() != 0 {
        return Err(fail("Stalled TLS shutdown exceeded deadline"));
    }
    drop(stalled);
    records.push(json!({"case":"stalled TLS handshake","seconds":started.elapsed().as_secs_f64()}));
    Ok(())
}

fn body_timeout(cert: &Path, key: &Path, records: &mut Vec<serde_json::Value>) -> Result<()> {
    let mut https = PrivateHttps::start(cert, key)?;
    let mut client = connect(client_config(cert)?)?;
    client.write_all(b"POST /body HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 64\r\nConnection: close\r\n\r\nx")?;
    let started = Instant::now();
    let mut byte = [0];
    match client.read(&mut byte) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::UnexpectedEof
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::BrokenPipe
            ) => {}
        _ => return Err(fail("Incomplete body remained open or returned a response")),
    }
    if started.elapsed() >= Duration::from_secs(3) {
        return Err(fail("Incomplete body did not expire"));
    }
    https.close()?;
    records
        .push(json!({"case":"incomplete body expires","seconds":started.elapsed().as_secs_f64()}));
    Ok(())
}

fn interrupted_body(cert: &Path, key: &Path, records: &mut Vec<serde_json::Value>) -> Result<()> {
    let mut https = PrivateHttps::start(cert, key)?;
    let mut client = connect(client_config(cert)?)?;
    client.write_all(b"POST /body HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 64\r\nConnection: close\r\n\r\nx")?;
    let started = Instant::now();
    https.close()?;
    if started.elapsed() >= Duration::from_secs(4)
        || https.worker_count() != 0
        || https.connection_count() != 0
    {
        return Err(fail("Incomplete body shutdown exceeded deadline"));
    }
    records.push(
        json!({"case":"incomplete body interrupted","seconds":started.elapsed().as_secs_f64()}),
    );
    Ok(())
}
