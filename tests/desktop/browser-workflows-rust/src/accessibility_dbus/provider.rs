use super::*;
impl Provider for &mut BusProvider {
    fn list_names(&mut self, timeout: Duration) -> Result<Vec<String>> {
        (**self).list_names(timeout)
    }
    fn pid(&mut self, owner: &str, timeout: Duration) -> Result<u32> {
        (**self).pid(owner, timeout)
    }
    fn describe(&mut self, reference: &(String, String), timeout: Duration) -> Result<Value> {
        (**self).describe(reference, timeout)
    }
    fn children(
        &mut self,
        reference: &(String, String),
        timeout: Duration,
    ) -> Result<Vec<(String, String)>> {
        (**self).children(reference, timeout)
    }
}
impl Provider for BusProvider {
    fn list_names(&mut self, timeout: Duration) -> Result<Vec<String>> {
        let connection = self.connection.clone();
        self.call(timeout, async move {
            let proxy = Proxy::new(
                &connection,
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
            )
            .await?;
            proxy.call("ListNames", &()).await
        })
    }
    fn pid(&mut self, owner: &str, timeout: Duration) -> Result<u32> {
        let connection = self.connection.clone();
        let owner = owner.to_owned();
        self.call(timeout, async move {
            let proxy = Proxy::new(
                &connection,
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
            )
            .await?;
            proxy
                .call("GetConnectionUnixProcessID", &(owner.as_str(),))
                .await
        })
    }
    fn describe(&mut self, reference: &(String, String), timeout: Duration) -> Result<Value> {
        let deadline = Instant::now() + timeout;
        let name = self.property(reference, "Name", remaining(deadline)?)?;
        let description = self.property(reference, "Description", remaining(deadline)?)?;
        let connection = self.connection.clone();
        let destination = reference.0.clone();
        let object = reference.1.clone();
        let words: Vec<u32> = self.call(remaining(deadline)?, async move {
            let proxy = Proxy::new(
                &connection,
                destination.as_str(),
                object.as_str(),
                "org.a11y.atspi.Accessible",
            )
            .await?;
            proxy.call("GetState", &()).await
        })?;
        let connection = self.connection.clone();
        let destination = reference.0.clone();
        let object = reference.1.clone();
        let role: String = self.call(remaining(deadline)?, async move {
            let proxy = Proxy::new(
                &connection,
                destination.as_str(),
                object.as_str(),
                "org.a11y.atspi.Accessible",
            )
            .await?;
            proxy.call("GetRoleName", &()).await
        })?;
        let pid = self.pid(&reference.0, remaining(deadline)?)?;
        let mut states = serde_json::Map::new();
        for (label, index) in [
            ("enabled", 8),
            ("focusable", 11),
            ("focused", 12),
            ("modal", 16),
            ("sensitive", 24),
            ("showing", 25),
            ("visible", 30),
        ] {
            states.insert(
                label.into(),
                json!(
                    words
                        .get(index / 32)
                        .is_some_and(|word| word & (1 << (index % 32)) != 0)
                ),
            );
        }
        Ok(
            json!({"reference":[reference.0,reference.1],"pid":pid,"name":name,"description":description,"role":role,
                    "states":states}),
        )
    }
    fn children(
        &mut self,
        reference: &(String, String),
        timeout: Duration,
    ) -> Result<Vec<(String, String)>> {
        let connection = self.connection.clone();
        let destination = reference.0.clone();
        let object = reference.1.clone();
        let rows: Vec<(String, OwnedObjectPath)> = self.call(timeout, async move {
            let proxy = Proxy::new(
                &connection,
                destination.as_str(),
                object.as_str(),
                "org.a11y.atspi.Accessible",
            )
            .await?;
            proxy.call("GetChildren", &()).await
        })?;
        Ok(rows
            .into_iter()
            .map(|(name, path)| (name, path.to_string()))
            .collect())
    }
}
