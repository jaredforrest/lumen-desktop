use super::*;
impl Context {
    pub(super) fn call(&self, program: &Path, args: &[&str]) -> Result<String> {
        let output = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .output()?;
        ensure(
            output.status.success(),
            format!(
                "{} {args:?}: {}",
                program.display(),
                String::from_utf8_lossy(&output.stderr)
            ),
        )?;
        Ok(String::from_utf8(output.stdout)?.trim().into())
    }
    pub(super) fn named(&self, name: &str, args: &[&str]) -> Result<String> {
        self.call(Path::new(name), args)
    }
    pub(super) fn launch(&mut self, program: &Path, args: &[&str], log: &str) -> Result<usize> {
        let file = File::create(self.opt.output.join(log))?;
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(&self.vars)
            .stdin(Stdio::null())
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file))
            .process_group(0)
            .spawn()?;
        self.procs.push(Managed(child));
        Ok(self.procs.len() - 1)
    }
    pub(super) fn sway(&self, args: &[&str]) -> Result<Value> {
        Ok(serde_json::from_str(&self.call(&self.swaymsg, args)?)?)
    }
    pub(super) fn tree(&self) -> Result<Value> {
        self.sway(&["-r", "-t", "get_tree"])
    }
    pub(super) fn windows(&self) -> Result<Vec<Value>> {
        let tree = self.tree()?;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        Ok(all
            .into_iter()
            .filter(|n| n["app_id"].as_str().is_some())
            .cloned()
            .collect())
    }
    pub(super) fn focus(&self, title: &str) -> Result<()> {
        let node = self
            .find(title)?
            .ok_or_else(|| fail(format!("Window {title} missing")))?;
        self.named("swaymsg", &[&format!("[con_id={}]", node["id"]), "focus"])?;
        Ok(())
    }
    pub(super) fn find(&self, title: &str) -> Result<Option<Value>> {
        Ok(self.windows()?.into_iter().find(|n| n["name"] == title))
    }
    pub(super) fn keys(&self, args: &[&str]) -> Result<()> {
        self.call(&self.opt.wtype, args)?;
        Ok(())
    }
}
