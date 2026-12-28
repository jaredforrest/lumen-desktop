use super::*;

impl Fixture {
    pub(super) fn call(&self, args: &[&str]) -> Result<(std::process::ExitStatus, String)> {
        let result = Command::new(program("timeout")?)
            .arg("5s")
            .arg(program("swaymsg")?)
            .args(args)
            .env_clear()
            .envs(&self.env)
            .output()?;
        Ok((result.status, String::from_utf8(result.stdout)?))
    }
    pub(super) fn tree(&self) -> Result<Value> {
        let (status, output) = self.call(&["-r", "-t", "get_tree"])?;
        require(
            status.success(),
            format!("Compositor tree unavailable: {status}"),
        )?;
        Ok(serde_json::from_str(&output)?)
    }
    pub(super) fn ipc(&self, request: &str) -> Result<Value> {
        let (status, output) = self.call(&["-r", request])?;
        require(
            status.success(),
            format!("Compositor command failed ({status}): {request}: {output}"),
        )?;
        Ok(serde_json::from_str(&output)?)
    }
    pub(super) fn command(
        &mut self,
        who: usize,
        action: &str,
        index: usize,
        value: i64,
    ) -> Result<()> {
        self.clients[who].command(action, index, value)?;
        let mut trace = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/artifacts/client-commands.jsonl")?;
        writeln!(
            trace,
            "{}",
            json!({"who":who,"action":action,"index":index,"value":value,"state":self.clients[who].state()?})
        )?;
        Ok(())
    }
    pub(super) fn xid(&mut self, who: usize, index: usize) -> Result<i64> {
        self.clients[who].xid(index)
    }
    pub(super) fn count(&mut self, who: usize, index: usize) -> Result<i64> {
        self.clients[who].key_count(index)
    }
    pub(super) fn node(&mut self, who: usize, index: usize) -> Result<Option<Value>> {
        let xid = self.xid(who, index)?;
        Ok(find_node(&self.tree()?, &|node| {
            node["window"].as_i64() == Some(xid)
        }))
    }
    pub(super) fn mapped(&mut self, who: usize, index: usize) -> Result<Value> {
        let result = wait(
            &format!("actual mapped X11 surface client {who} index {index}"),
            || self.node(who, index),
        );
        if result.is_err() {
            fs::write(
                "/artifacts/mapped-timeout.json",
                serde_json::to_vec_pretty(
                    &json!({"who":who,"index":index,"client":self.clients[who].state()?,"tree":self.tree()?}),
                )?,
            )?;
        }
        result
    }
    pub(super) fn relation(&mut self, who: usize, index: usize) -> Result<Value> {
        Ok(self
            .node(who, index)?
            .map(|node| node["lumen_relationships"].clone())
            .unwrap_or(Value::Null))
    }
    pub(super) fn map(&mut self, who: usize, index: usize) -> Result<Value> {
        self.command(who, "map", index, 0)?;
        self.mapped(who, index)
    }
    pub(super) fn location(&mut self, who: usize, index: usize) -> Result<Option<String>> {
        let xid = self.xid(who, index)?;
        Ok(workspace_for(&self.tree()?, xid, ""))
    }
    pub(super) fn focused(&mut self, who: usize, index: usize) -> Result<bool> {
        Ok(self
            .node(who, index)?
            .is_some_and(|node| node["focused"] == true))
    }
    pub(super) fn focus(
        &mut self,
        who: usize,
        index: usize,
        target: Option<(usize, usize)>,
    ) -> Result<()> {
        let node = self.mapped(who, index)?;
        self.ipc(&format!("[con_id={}] focus", i(&node, "id")?))?;
        let (target_who, target_index) = target.unwrap_or((who, index));
        wait("exact native focus", || {
            Ok(self.focused(target_who, target_index)?.then_some(()))
        })
    }
    pub(super) fn type_only(
        &mut self,
        who: usize,
        index: usize,
        others: &[(usize, usize)],
    ) -> Result<()> {
        let target_before = self.count(who, index)?;
        let mut bystanders = Vec::new();
        for &(other, slot) in others {
            bystanders.push((other, slot, self.count(other, slot)?));
        }
        self.keyboard.type_a()?;
        thread::sleep(Duration::from_millis(120));
        wait("actual X11 key event", || {
            Ok((self.count(who, index)? == target_before + 1).then_some(()))
        })?;
        for (other, slot, before) in bystanders {
            require(
                self.count(other, slot)? == before,
                "Keyboard reached bystander",
            )?;
        }
        Ok(())
    }
    pub(super) fn relation_wait(
        &mut self,
        label: &str,
        predicate: impl Fn(&Value) -> bool,
        who: usize,
        index: usize,
    ) -> Result<()> {
        wait(label, || {
            Ok(predicate(&self.relation(who, index)?).then_some(()))
        })
    }
    pub(super) fn node_wait(
        &mut self,
        label: &str,
        predicate: impl Fn(Option<&Value>) -> bool,
        who: usize,
        index: usize,
    ) -> Result<()> {
        wait(label, || {
            let node = self.node(who, index)?;
            Ok(predicate(node.as_ref()).then_some(()))
        })
    }
}
