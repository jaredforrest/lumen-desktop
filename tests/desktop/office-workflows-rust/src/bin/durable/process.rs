use super::*;
impl Provider {
    pub(super) fn start(writer: &Path, out: &Path, index: usize, app: &str) -> Result<Self> {
        let child = Command::new(writer)
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(File::create(out.join(format!("provider-{index}.log")))?)
            .process_group(0)
            .spawn()?;
        let mut result = Self {
            tool: if app == "sheet" {
                "execute_command"
            } else {
                "run_command"
            },
            child,
            serial: 0,
            index,
            facts: Vec::new(),
            closed: false,
        };
        result.initialize()?;
        Ok(result)
    }
}

include!("../shared_history/close.rs");
