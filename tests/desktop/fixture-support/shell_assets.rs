use super::*;
pub(super) fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    for row in fs::read_dir(source)? {
        let entry = row?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &destination)?;
        } else if path.is_file() {
            fs::copy(path, destination)?;
        }
    }
    Ok(())
}
pub(super) fn launcher_values(launcher: &Path) -> Result<BTreeMap<String, String>> {
    let raw = Command::new(launcher).arg("--print-env0").output()?;
    require(raw.status.success(), "Launcher environment failed")?;
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for row in raw.stdout.split(|byte| *byte == 0) {
        if let Some(index) = row.iter().position(|byte| *byte == b'=') {
            values.insert(
                String::from_utf8(row[..index].to_vec())?,
                String::from_utf8(row[index + 1..].to_vec())?,
            );
        }
    }
    Ok(values)
}

impl Fixture {
    pub(super) fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(&self.env);
        command
    }
    pub fn call(&self, program: &str, args: &[&str]) -> Result<String> {
        let output = self.command(program, args).output()?;
        if !output.status.success() {
            let reason = String::from_utf8_lossy(&output.stderr);
            return Err(fail(format!("{program} {args:?}: {reason}")));
        }
        Ok(String::from_utf8(output.stdout)?.trim().to_owned())
    }
}
