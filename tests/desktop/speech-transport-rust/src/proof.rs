use super::*;
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn source_proof(archive: &Path) -> Result<Value> {
    let listing = Command::new(env!("LUMEN_TAR"))
        .args(["-tf"])
        .arg(archive)
        .output()?;
    if !listing.status.success() {
        return Err(fail("Cannot list pinned speech source archive"));
    }
    let listing = String::from_utf8(listing.stdout)?;
    let member = listing
        .lines()
        .find(|line| line.ends_with("/src/modules/generic.c"))
        .ok_or("Missing generic module source")?;
    let extraction = Command::new(env!("LUMEN_TAR"))
        .args(["-xOf"])
        .arg(archive)
        .arg(member)
        .output()?;
    if !extraction.status.success() || extraction.stdout.len() > 1024 * 1024 {
        return Err(fail("Unexpected generic module source"));
    }
    let body = extraction.stdout;
    let sha = digest(&body);
    if sha != "db6ee64b64ff1a057f452a3567af7d4ad4b4538bdacb7fcb86e9e6f7e36b1c7c"
        || !body
            .windows(b"message = g_string_append(message, \"'\\\\''\");".len())
            .any(|part| part == b"message = g_string_append(message, \"'\\\\''\");")
    {
        return Err(fail(
            "Review changed speech module quoting before using this observer",
        ));
    }
    Ok(json!({"archive": archive, "genericSourceSha256": sha, "quotedDataArgument": true}))
}

pub(super) fn shell_proof(dispatcher: &Path) -> Result<Value> {
    let proof: Value = serde_json::from_slice(&fs::read(
        dispatcher.join("share/lumen-fixtures/speech-shell.json"),
    )?)?;
    let shell = Path::new(proof["shell"].as_str().ok_or("Missing shell proof")?);
    let binary = dispatcher.join("libexec/speech-dispatcher-modules/sd_generic");
    let content = fs::read(&binary)?;
    if !shell.starts_with("/nix/store")
        || shell.file_name().is_none_or(|name| name != "bash")
        || !shell.is_file()
        || !content
            .windows(shell.as_os_str().len())
            .any(|part| part == shell.as_os_str().as_encoded_bytes())
    {
        return Err(fail("Generic fixture does not contain its pinned shell"));
    }
    let mut object = proof.as_object().ok_or("Invalid shell proof")?.clone();
    object.insert("genericBinarySha256".into(), json!(digest(&content)));
    Ok(Value::Object(object))
}
