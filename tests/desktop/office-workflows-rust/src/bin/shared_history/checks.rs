use super::*;
pub(super) fn verify_logs(o: &Options) -> Result<()> {
    for entry in fs::read_dir(&o.output)? {
        let path = entry?.path();
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("provider-"))
        {
            let log = fs::read_to_string(path)?;
            ensure(
                !["warning:", "ResourceWarning", "Exception ignored"]
                    .iter()
                    .any(|word| log.contains(word)),
                "Provider warning emitted",
            )?;
        }
    }
    Ok(())
}
pub(super) fn verify(
    source: &Path,
    archive: &Path,
    source_hash: &str,
    message: &str,
) -> Result<()> {
    ensure(
        digest(source)? == source_hash
            && archive.metadata()?.permissions().mode() & 0o777 == 0o600
            && archive
                .parent()
                .ok_or("Archive parent")?
                .metadata()?
                .permissions()
                .mode()
                & 0o777
                == 0o700,
        message,
    )?;
    let mut entries = fs::read_dir(archive.parent().ok_or("Archive parent")?)?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    entries.sort();
    ensure(
        entries == ["archive", "lock"],
        "Abandoned archive staging files",
    )?;

    Ok(())
}
impl Provider {
    pub(super) fn initialize(&mut self) -> Result<()> {
        self.rpc(
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},
                    "clientInfo":{"name":"disposable-history-acceptance","version":"1"}}),
            META,
        )?;
        Ok(())
    }
    pub(super) fn cmd(&mut self, name: &str, data: Value) -> Result<Value> {
        self.command_budget(name, data, false, META)
    }
    pub(super) fn refusal(&mut self, data: Value, needle: &str) -> Result<()> {
        let result = self.command_budget("file.history", data, true, META)?;
        ensure(
            result.as_str().is_some_and(|s| s.contains(needle)),
            "Expected explicit history refusal",
        )
    }

    pub(super) fn command_budget(
        &mut self,
        name: &str,
        data: Value,
        expected_error: bool,
        budget: usize,
    ) -> Result<Value> {
        let result = self.rpc(
            "tools/call",
            json!({"name":self.tool,"arguments":{"command":name,"params":data}}),
            budget,
        )?;
        ensure(
            result["isError"].as_bool().unwrap_or(false) == expected_error,
            format!("Unexpected tool status: {name}"),
        )?;
        let raw = result["content"][0]["text"]
            .as_str()
            .ok_or("Missing provider text")?;
        self.facts.push(
            json!({"session":self.index,"command":name,"error":expected_error,
                    "responseSha256":hash(raw.as_bytes())}),
        );
        if expected_error {
            Ok(Value::String(raw.to_owned()))
        } else {
            Ok(serde_json::from_str(raw)?)
        }
    }
}

pub(super) fn isolated(source: &Path, output: &Path, exe: PathBuf) -> Result<Command> {
    let executable = if exe.starts_with(source) {
        Path::new("/source").join(exe.strip_prefix(source)?)
    } else {
        exe
    };
    let mut command = Command::new("lumen-application-isolation");
    command
        .args(["run", "--source"])
        .arg(source)
        .arg("--output")
        .arg(output)
        .arg("--")
        .arg(executable);
    Ok(command)
}
