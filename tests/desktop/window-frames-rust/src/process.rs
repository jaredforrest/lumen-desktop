use super::*;

pub(super) fn output(
    program: &str,
    args: &[&str],
    env: &BTreeMap<String, String>,
) -> Result<Vec<u8>> {
    let result = Command::new("timeout")
        .arg("10s")
        .arg(program)
        .args(args)
        .env_clear()
        .envs(env)
        .output()?;
    ensure(
        result.status.success(),
        format!(
            "{program} {args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    Ok(result.stdout)
}
pub(super) fn call(program: &str, args: &[&str], env: &BTreeMap<String, String>) -> Result<String> {
    Ok(String::from_utf8(output(program, args, env)?)?
        .trim()
        .to_owned())
}

impl Children {
    pub(super) fn launch(
        &mut self,
        program: &str,
        args: &[&str],
        env: &BTreeMap<String, String>,
        log: &Path,
        interactive: bool,
    ) -> Result<usize> {
        let file = File::create(log)?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(env)
            .stdin(if interactive {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        self.0.push(child);
        Ok(self.0.len() - 1)
    }
    pub(super) fn write(&mut self, index: usize, text: &str) -> Result<()> {
        let stream = self.0[index].stdin.as_mut().ok_or("Process has no stdin")?;
        stream.write_all(text.as_bytes())?;
        stream.flush()?;
        Ok(())
    }
    pub(super) fn terminate(&mut self, index: usize) -> Result<()> {
        let child = &mut self.0[index];
        if child.try_wait()?.is_none() {
            // SAFETY: process_group(0) made this unreaped child its own group leader.
            unsafe {
                libc::killpg(child.id() as i32, libc::SIGTERM);
            }
            let _ = child.wait();
        }
        Ok(())
    }
}
#[path = "../../fixture-support/group_cleanup.rs"]
mod group_cleanup;

impl Drop for Children {
    fn drop(&mut self) {
        group_cleanup::stop(&mut self.0, Duration::from_secs(3));
    }
}
