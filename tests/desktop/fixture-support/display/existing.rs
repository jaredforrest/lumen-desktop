impl Session {
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
    pub fn child_pid(&self, index: usize) -> u32 {
        self.children[index].child.id()
    }
    pub fn existing(output: &Path, launcher: &Path, sway: &Path, prefix: &str) -> Result<Self> {
        let scratch = output.join(".native-input-init");
        let mut session = Self::new(&scratch, launcher, sway, prefix)?;
        fs::remove_dir(&scratch)?;
        session.out = fs::canonicalize(output)?;
        Ok(session)
    }
}
