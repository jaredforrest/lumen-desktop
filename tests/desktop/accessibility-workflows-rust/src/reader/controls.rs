use super::*;

impl Harness {
    pub(super) fn focus_ref(&self, reference: &Reference) -> Result<()> {
        let bus = self.a11y.as_ref().ok_or("AT-SPI")?;
        let result: bool = self.rt.block_on(async {
            let proxy = Proxy::new(
                bus,
                reference.0.as_str(),
                reference.1.as_str(),
                "org.a11y.atspi.Component",
            )
            .await?;
            proxy.call("GrabFocus", &()).await
        })?;
        ensure(result, "Captured accessible focus failed")
    }
    pub(super) fn action_ref(&self, reference: &Reference) -> Result<bool> {
        let bus = self.a11y.as_ref().ok_or("AT-SPI")?;
        Ok(self.rt.block_on(async {
            let proxy = Proxy::new(
                bus,
                reference.0.as_str(),
                reference.1.as_str(),
                "org.a11y.atspi.Action",
            )
            .await?;
            proxy.call("DoAction", &(0_i32,)).await
        })?)
    }
    pub(super) fn state_bits(&self, reference: &Reference) -> Result<Vec<u32>> {
        let bus = self.a11y.as_ref().ok_or("AT-SPI")?;
        Ok(self.rt.block_on(async {
            let proxy = Proxy::new(
                bus,
                reference.0.as_str(),
                reference.1.as_str(),
                "org.a11y.atspi.Accessible",
            )
            .await?;
            proxy.call("GetState", &()).await
        })?)
    }
    pub(super) fn state_has(&self, reference: &Reference, bit: usize) -> Result<bool> {
        let states = self.state_bits(reference)?;
        Ok(states
            .get(bit / 32)
            .is_some_and(|word| word & (1 << (bit % 32)) != 0))
    }
    pub(super) fn text_caret(&self, reference: &Reference) -> Result<i32> {
        let bus = self.a11y.as_ref().ok_or("AT-SPI")?;
        let value: zbus::zvariant::OwnedValue = self.rt.block_on(async {
            let proxy = Proxy::new(
                bus,
                reference.0.as_str(),
                reference.1.as_str(),
                "org.freedesktop.DBus.Properties",
            )
            .await?;
            proxy
                .call("Get", &("org.a11y.atspi.Text", "CaretOffset"))
                .await
        })?;
        Ok(i32::try_from(value)?)
    }
    pub(super) fn set_caret(&self, reference: &Reference, index: i32) -> Result<bool> {
        let bus = self.a11y.as_ref().ok_or("AT-SPI")?;
        Ok(self.rt.block_on(async {
            let proxy = Proxy::new(
                bus,
                reference.0.as_str(),
                reference.1.as_str(),
                "org.a11y.atspi.Text",
            )
            .await?;
            proxy.call("SetCaretOffset", &(index,)).await
        })?)
    }
    pub(super) fn reader_command(
        &self,
        path: &Path,
        command: &str,
        env_override: Option<&BTreeMap<String, String>>,
    ) -> Result<(i32, Value)> {
        let output = Command::new(path)
            .arg(command)
            .env_clear()
            .envs(env_override.unwrap_or(&self.env))
            .output()?;
        let value: Value = serde_json::from_slice(&output.stdout)?;
        Ok((output.status.code().unwrap_or(1), value))
    }
}
