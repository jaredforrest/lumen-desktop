use super::{Command, Path, Policy, Read, TcpListener, fs};
pub(super) fn listener(policy: &Policy) -> std::io::Result<TcpListener> {
    let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
    sock.bind_device(Some(b"tailscale0"))?;
    sock.set_reuse_address(true)?;
    sock.bind(&policy.listen.into())?;
    sock.listen(8)?;
    sock.set_nonblocking(true)?;
    let listener = TcpListener::from_std(sock.into())?;
    Ok(listener)
}
pub(super) async fn issue_code(policy: &Policy) -> Result<String, Box<dyn std::error::Error>> {
    let code = format!(
        "{:06}",
        u64::from_le_bytes(random()?[..8].try_into()?) % 1_000_000
    );
    let file = Path::new(&std::env::var("RUNTIME_DIRECTORY")?).join("code");
    fs::write(&file, &code)?;
    if !Command::new("setfacl")
        .args(["-m", &format!("u:{}:r", policy.requester)])
        .arg(&file)
        .status()
        .await?
        .success()
    {
        return Err("Cannot grant code access".into());
    }
    Ok(code)
}
pub(super) fn random() -> std::io::Result<[u8; 32]> {
    let mut bytes = [0; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}
