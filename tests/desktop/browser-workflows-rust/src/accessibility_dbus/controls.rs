use super::*;
impl BusProvider {
    pub fn focus(&self, reference: &(String, String), timeout: Duration) -> Result<bool> {
        let connection = self.connection.clone();
        let destination = reference.0.clone();
        let object = reference.1.clone();
        self.call(timeout, async move {
            let proxy = Proxy::new(
                &connection,
                destination.as_str(),
                object.as_str(),
                "org.a11y.atspi.Component",
            )
            .await?;
            proxy.call("GrabFocus", &()).await
        })
    }
    pub fn bounds(
        &self,
        reference: &(String, String),
        timeout: Duration,
    ) -> Result<(i32, i32, i32, i32)> {
        let connection = self.connection.clone();
        let destination = reference.0.clone();
        let object = reference.1.clone();
        self.call(timeout, async move {
            let proxy = Proxy::new(
                &connection,
                destination.as_str(),
                object.as_str(),
                "org.a11y.atspi.Component",
            )
            .await?;
            proxy.call("GetExtents", &(0_u32,)).await
        })
    }
    pub fn focus_captured(&mut self, row: &Value) -> Result<()> {
        let reference = captured_reference(row)?;
        let current = self.describe(&reference, Duration::from_secs(3))?;
        for key in ["pid", "name", "role"] {
            if current[key] != row[key] {
                return Err(fail("Captured application control changed"));
            }
        }
        if current["states"]["showing"] != true || current["states"]["sensitive"] != true {
            return Err(fail("Captured application control changed"));
        }
        if !self.focus(&reference, Duration::from_millis(500))? {
            return Err(fail(
                "Application control does not support accessible focus",
            ));
        }
        Ok(())
    }
    pub fn bounds_captured(&mut self, row: &Value) -> Result<(i32, i32, i32, i32)> {
        let reference = captured_reference(row)?;
        let current = self.describe(&reference, Duration::from_secs(3))?;
        for key in ["pid", "name", "role", "description"] {
            if current[key] != row[key] {
                return Err(fail("Captured application control changed"));
            }
        }
        if current["states"]["showing"] != true || current["states"]["sensitive"] != true {
            return Err(fail("Captured application control changed"));
        }
        let bounds = self.bounds(&reference, Duration::from_millis(500))?;
        if bounds.2 <= 0 || bounds.3 <= 0 {
            return Err(fail("Application control has no painted extent"));
        }
        Ok(bounds)
    }
}
fn captured_reference(row: &Value) -> Result<(String, String)> {
    let values = row["reference"].as_array().ok_or("accessible reference")?;
    Ok((
        values
            .first()
            .and_then(Value::as_str)
            .ok_or("accessible owner")?
            .into(),
        values
            .get(1)
            .and_then(Value::as_str)
            .ok_or("accessible object")?
            .into(),
    ))
}
