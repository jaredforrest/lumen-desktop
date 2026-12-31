use super::{
    BASE, BASE_51, INTERFACE, Owner, Reader, Result, SERVICE_51, Value, command_kind, json, timeout,
};
impl Reader {
    fn unlocked(&mut self) -> Result<String> {
        if self.authority.snapshot() != json!({"known":true,"locked":false}) {
            return Err("session_unavailable".into());
        }
        self.authority
            .signature()
            .ok_or("session_unavailable".into())
    }
    async fn unchanged(&mut self, captured: &Owner, lock: &Option<String>) -> Result<bool> {
        Ok(&self.owner().await? == captured
            && lock
                .as_ref()
                .is_none_or(|before| self.unlocked().as_ref() == Ok(before)))
    }
    async fn check_action(&self, proxy: &zbus::Proxy<'_>, action: &str) -> Result<()> {
        let available: Vec<(String, String)> =
            timeout(self.remaining()?, proxy.call("ListCommands", &()))
                .await
                .map_err(|_| "provider_timeout")?
                .map_err(|_| "reader_unavailable")?;
        if !available.iter().any(|(name, _)| name == action) {
            return Err("unsupported_command".into());
        }
        Ok(())
    }
    pub(super) async fn execute(&mut self, command: &str) -> Result<Value> {
        let (module, action) = command_kind(command).ok_or("unsupported_command")?;
        let lock = if command == "stop" {
            None
        } else {
            Some(self.unlocked()?)
        };
        let captured = self.owner().await?;
        let modern = captured.service == SERVICE_51;
        let base = if modern { BASE_51 } else { BASE };
        let path = format!("{base}{module}");
        let interface = if modern {
            format!("org.gnome.Orca1.{module}")
        } else {
            INTERFACE.into()
        };
        let proxy = zbus::Proxy::new(
            &self.connection,
            captured.name.as_str(),
            path.as_str(),
            interface.as_str(),
        )
        .await
        .map_err(|_| "reader_unavailable")?;
        if !modern {
            self.check_action(&proxy, action).await?;
        }
        if !self.unchanged(&captured, &lock).await? {
            return Err("source_changed".into());
        }
        self.dispatched = true;
        let accepted = self.invoke(&proxy, modern, action).await?;
        if !self.unchanged(&captured, &lock).await? {
            return Err("dispatch_state_changed".into());
        }
        if !accepted {
            return Err("command_rejected".into());
        }
        Ok(json!({"accepted":true,"command":command,"dispatched":true}))
    }
}
impl Reader {
    async fn invoke(&self, proxy: &zbus::Proxy<'_>, modern: bool, action: &str) -> Result<bool> {
        let reply = if modern {
            timeout(self.remaining()?, proxy.call(action, &(false,))).await
        } else {
            timeout(
                self.remaining()?,
                proxy.call("ExecuteCommand", &(action, false)),
            )
            .await
        };
        let accepted: bool = reply
            .map_err(|_| "provider_timeout")?
            .map_err(|_| "reader_unavailable")?;
        Ok(accepted)
    }
}
