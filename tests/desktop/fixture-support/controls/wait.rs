use super::*;

impl Driver {
    pub(crate) fn wait_for(
        &self,
        label: &str,
        mut probe: impl FnMut() -> Result<bool>,
    ) -> Result<()> {
        wait(label, || probe().map(|value| value.then_some(())))?;
        Ok(())
    }
}
