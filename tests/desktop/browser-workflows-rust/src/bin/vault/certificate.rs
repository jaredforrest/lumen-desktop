use super::*;

pub(super) fn generate_certificate(o: &Options) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let cert = PathBuf::from("/home/fixture/fixture-cert.pem");
    let key = PathBuf::from("/home/fixture/fixture-key.pem");
    let ca = PathBuf::from("/home/fixture/fixture-ca.pem");
    let ca_key = PathBuf::from("/home/fixture/fixture-ca-key.pem");
    let request = PathBuf::from("/home/fixture/fixture.csr");
    let extensions = PathBuf::from("/home/fixture/fixture.ext");
    create_root(o, &ca_key, &ca)?;
    create_request(o, &key, &request, &extensions)?;
    sign(o, &request, (&ca, &ca_key), &extensions, &cert)?;
    trust(o)?;
    Ok((cert, key, ca))
}

fn create_root(o: &Options, ca_key: &Path, ca: &Path) -> Result<()> {
    let root = Command::new(&o.tls_tool)
        .args([
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=Disposable fixture CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
            "-keyout",
        ])
        .arg(&ca_key)
        .arg("-out")
        .arg(&ca)
        .output()?;
    if !root.status.success() {
        return Err(fail("Disposable CA generation failed"));
    }
    Ok(())
}
fn create_request(o: &Options, key: &Path, request: &Path, extensions: &Path) -> Result<()> {
    let leaf = Command::new(&o.tls_tool)
        .args([
            "req",
            "-new",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-subj",
            "/CN=127.0.0.1",
            "-keyout",
        ])
        .arg(&key)
        .arg("-out")
        .arg(&request)
        .output()?;
    if !leaf.status.success() {
        return Err(fail("Disposable leaf request failed"));
    }
    fs::write(
        &extensions,
        "subjectAltName=IP:127.0.0.1,DNS:localhost\nbasicConstraints=critical,CA:FALSE\n\
            extendedKeyUsage=serverAuth\nkeyUsage=digitalSignature,keyEncipherment\n",
    )?;
    Ok(())
}
fn sign(
    o: &Options,
    request: &Path,
    (ca, ca_key): (&Path, &Path),
    extensions: &Path,
    cert: &Path,
) -> Result<()> {
    let mut launch = Command::new(&o.tls_tool);
    launch
        .args(["x509", "-req", "-days", "1", "-CAcreateserial", "-in"])
        .arg(&request)
        .arg("-CA")
        .arg(&ca)
        .arg("-CAkey")
        .arg(&ca_key);
    launch
        .arg("-extfile")
        .arg(&extensions)
        .arg("-out")
        .arg(&cert);
    let signed = launch.output()?;
    if !signed.status.success() {
        return Err(fail("Disposable leaf signing failed"));
    }
    Ok(())
}
fn trust(o: &Options) -> Result<()> {
    let trust = PathBuf::from("/home/fixture/.pki/nssdb");
    fs::create_dir_all(&trust)?;
    for args in [
        vec![
            "-N",
            "-d",
            "sql:/home/fixture/.pki/nssdb",
            "--empty-password",
        ],
        vec![
            "-A",
            "-d",
            "sql:/home/fixture/.pki/nssdb",
            "-n",
            "Disposable fixture",
            "-t",
            "C,,",
            "-i",
            "/home/fixture/fixture-ca.pem",
        ],
    ] {
        if !Command::new(&o.trust_tool)
            .args(args)
            .output()?
            .status
            .success()
        {
            return Err(fail("Private browser trust setup failed"));
        }
    }
    Ok(())
}
