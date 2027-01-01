use super::*;
pub(super) fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

pub(super) fn call(
    program: &str,
    args: &[&str],
    envs: &BTreeMap<String, String>,
) -> Result<String> {
    let output = Command::new("timeout")
        .args(["8s", program])
        .args(args)
        .env_clear()
        .envs(envs)
        .output()?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(fail(format!("{program} failed: {message}")));
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

pub(super) fn parse_environment(output: &[u8]) -> Result<BTreeMap<String, String>> {
    let mut values = BTreeMap::new();
    for row in output
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        if let Some((name, value)) = std::str::from_utf8(row)?.split_once('=') {
            values.insert(name.to_owned(), value.to_owned());
        }
    }
    Ok(values)
}
