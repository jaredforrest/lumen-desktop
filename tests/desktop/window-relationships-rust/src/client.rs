use super::*;
impl Fixture<'_> {
    pub(super) fn ipc(&self, args: &[&str], allow_error: bool) -> Result<Value> {
        let output = Command::new("timeout")
            .arg("4s")
            .arg(&self.swaymsg)
            .arg("-r")
            .args(args)
            .env_clear()
            .envs(&self.values)
            .output()?;
        if !allow_error {
            require(
                output.status.success(),
                format!(
                    "Sway IPC {:?} failed: {}",
                    args,
                    String::from_utf8_lossy(&output.stderr)
                ),
            )?;
        }
        Ok(serde_json::from_slice(&output.stdout)?)
    }
    pub(super) fn yes(&self, command: &str) -> Result<()> {
        let reply = self.ipc(&[command], false)?;
        require(
            reply
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == true)),
            format!("Sway command rejected: {command}: {reply}"),
        )
    }
    pub(super) fn no(&self, command: &str) -> Result<()> {
        let reply = self.ipc(&[command], true)?;
        require(
            reply
                .as_array()
                .is_some_and(|rows| rows.iter().all(|row| row["success"] == false)),
            format!("Sway command unexpectedly succeeded: {command}: {reply}"),
        )
    }
    pub(super) fn tree(&self) -> Result<Value> {
        self.ipc(&["-t", "get_tree"], false)
    }
    pub(super) fn observed(&self) -> Result<BTreeMap<i64, Value>> {
        let mut nodes = Vec::new();
        find_node(
            &self.tree()?,
            &|node| {
                node["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("Relationship "))
            },
            &mut nodes,
        );
        let mut result = BTreeMap::new();
        for node in nodes {
            let name = node["name"].as_str().ok_or("Relationship name missing")?;
            let number: i64 = name
                .split_whitespace()
                .last()
                .ok_or("Relationship number missing")?
                .parse()?;
            result.insert(number, node);
        }
        Ok(result)
    }
    pub(super) fn row(&self, number: i64) -> Result<Value> {
        self.observed()?
            .remove(&number)
            .ok_or_else(|| fail(format!("Relationship {number} missing")))
    }
    pub(super) fn context(&self, action: &str, value: &Value) -> Result<Value> {
        command_json(&self.options.state, action, value, &self.values)
    }
    pub(super) fn focus(&self, number: i64, expected: Option<i64>) -> Result<()> {
        let target = expected.unwrap_or(number);
        let target_text = target.to_string();
        let log = self.options.output.join("client.log");
        let before = fs::read_to_string(&log)?.len();
        self.yes(&format!("[con_id={}] focus", id(&self.row(number)?)?))?;
        wait("focused relationship window", || {
            let rows = self.observed()?;
            let focused = rows
                .values()
                .find(|row| row["focused"] == true)
                .and_then(|row| row["id"].as_i64());
            Ok((focused
                == Some(id(rows
                    .get(&target)
                    .ok_or("Expected focus target missing")?)?))
            .then_some(()))
        })?;
        call(&self.options.keyboard, &["x"], &self.values)?;
        wait("actual keyboard recipient", || {
            let text = fs::read_to_string(&log)?;
            let suffix = text.get(before..).ok_or("Client log shrank")?;
            let keys = suffix
                .lines()
                .filter(|line| line.starts_with("key ") && line.ends_with(" 1"))
                .collect::<Vec<_>>();
            if keys.is_empty() {
                return Ok(None);
            }
            require(
                keys.iter()
                    .all(|line| line.split_whitespace().nth(1) == Some(target_text.as_str())),
                format!("Keyboard reached wrong window: {keys:?}"),
            )?;
            Ok(Some(()))
        })
    }
    pub(super) fn command(&mut self, text: &str) -> Result<()> {
        let log = self.options.output.join("client.log");
        let before = fs::read_to_string(&log)?.len();
        self.children.send(self.client, text)?;
        wait(&format!("client ack {text}"), || {
            let content = fs::read_to_string(&log)?;
            let suffix = content.get(before..).ok_or("Client log shrank")?;
            Ok(suffix.contains(&format!("ack {text}")).then_some(()))
        })
    }
}
