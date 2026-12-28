use super::*;

pub(super) fn cli(
    o: &Options,
    environment: &BTreeMap<String, String>,
    args: &[&str],
    session: Option<&str>,
    success: bool,
) -> Result<String> {
    let mut local = environment.clone();
    local.insert(
        "BITWARDENCLI_APPDATA_DIR".into(),
        "/home/fixture/cli".into(),
    );
    local.insert("BW_NOINTERACTION".into(), "true".into());
    if let Some(session) = session {
        local.insert("BW_SESSION".into(), session.into());
    }
    let pairs = local
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect::<Vec<_>>();
    let result = run_cli(&o.cli, args, &pairs, Duration::from_secs(30))?;
    if result.status.success() != success {
        return Err(fail(format!(
            "Unexpected disposable CLI outcome: {}",
            args.first().unwrap_or(&"?")
        )));
    }
    let output = String::from_utf8(result.stdout)?.trim().to_owned();
    Ok(output)
}
