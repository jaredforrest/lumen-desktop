use super::*;
#[interface(name = "org.freedesktop.impl.portal.PermissionStore")]
impl Store {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        self.0.lock().unwrap().version
    }

    fn list(&self, table: &str) -> Result<Vec<String>, ProviderError> {
        let state = self.0.lock().unwrap();
        if table == state.blocked {
            return Err(ProviderError::AccessDenied("Fixture policy denied".into()));
        }
        Ok(state
            .tables
            .get(table)
            .map(|rows| rows.keys().cloned().collect())
            .unwrap_or_default())
    }

    fn lookup(
        &self,
        table: &str,
        resource: &str,
    ) -> Result<(Permissions, OwnedValue), ProviderError> {
        let values = self.0.lock().unwrap().entry(table, resource)?;
        Ok((values, metadata("PRIVATE_PROVIDER_METADATA_DO_NOT_EXPORT")?))
    }

    async fn set_permission(
        &self,
        table: &str,
        create: bool,
        resource: &str,
        app: &str,
        values: Vec<String>,
        #[zbus(signal_emitter)] context: SignalEmitter<'_>,
    ) -> Result<(), ProviderError> {
        if create {
            return Err(ProviderError::InvalidArgs("Create is unsupported".into()));
        }
        self.update(context, table, resource, app, Some(values))
            .await
    }

    async fn delete_permission(
        &self,
        table: &str,
        resource: &str,
        app: &str,
        #[zbus(signal_emitter)] context: SignalEmitter<'_>,
    ) -> Result<(), ProviderError> {
        self.update(context, table, resource, app, None).await
    }

    #[zbus(signal)]
    async fn changed(
        context: &SignalEmitter<'_>,
        table: &str,
        resource: &str,
        deleted: bool,
        data: OwnedValue,
        permissions: Permissions,
    ) -> zbus::Result<()>;
}

impl Store {
    async fn update(
        &self,
        context: SignalEmitter<'_>,
        table: &str,
        resource: &str,
        app: &str,
        values: Option<Vec<String>>,
    ) -> Result<(), ProviderError> {
        let changed = {
            let mut state = self
                .0
                .lock()
                .map_err(|_| ProviderError::Failed("Permission state unavailable".into()))?;
            state.update(table, resource, app, values)?
        };
        if let Some(permissions) = changed {
            Self::changed(
                &context,
                table,
                resource,
                false,
                metadata("private")?,
                permissions,
            )
            .await
            .map_err(|error| ProviderError::Failed(error.to_string()))?;
        }
        Ok(())
    }
}

impl State {
    fn update(
        &mut self,
        table: &str,
        resource: &str,
        app: &str,
        values: Option<Vec<String>>,
    ) -> Result<Option<Permissions>, ProviderError> {
        if values.is_none() && self.version < 2 {
            return Err(ProviderError::UnknownMethod("Not supported".into()));
        }
        let mut entry = self.entry(table, resource)?;
        self.calls.push(match &values {
            Some(values) => json!(["SetPermission", table, resource, app, values]),
            None => json!(["DeletePermission", table, resource, app]),
        });
        if self.ignore {
            return Ok(None);
        }
        match values {
            Some(values) => entry.insert(app.into(), values),
            None => entry.remove(app),
        };
        self.tables
            .get_mut(table)
            .ok_or_else(|| ProviderError::Failed("Permission table missing".into()))?
            .insert(resource.into(), entry.clone().into_iter().collect());
        Ok(Some(entry))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "org.example.First";

    #[test]
    fn reports_the_persisted_permissions_after_each_change() -> Result<(), ProviderError> {
        let mut state = State::new();
        let deny = vec![String::from("no")];
        let changed = state.update("devices", "camera", APP, Some(deny.clone()))?;
        let saved = state.entry("devices", "camera")?;
        assert_eq!(saved.get(APP), Some(&deny));
        assert_eq!(changed, Some(saved));
        let removed = state.update("devices", "camera", APP, None)?;
        let saved = state.entry("devices", "camera")?;
        assert!(!saved.contains_key(APP));
        assert!(saved.contains_key("org.example.Second"));
        assert_eq!(removed, Some(saved));
        assert_eq!(
            state.calls,
            vec![
                json!(["SetPermission", "devices", "camera", APP, deny]),
                json!(["DeletePermission", "devices", "camera", APP]),
            ]
        );
        Ok(())
    }

    #[test]
    fn unimplemented_or_ignored_changes_leave_the_table_untouched() -> Result<(), ProviderError> {
        let mut state = State::new();
        let initial = state.entry("devices", "camera")?;
        state.version = 1;
        assert!(matches!(
            state.update("devices", "camera", APP, None),
            Err(ProviderError::UnknownMethod(_))
        ));
        assert!(state.calls.is_empty());
        state.version = 2;
        state.ignore = true;
        assert!(state.update("devices", "camera", APP, None)?.is_none());
        assert_eq!(state.calls.len(), 1);
        assert_eq!(initial, state.entry("devices", "camera")?);
        Ok(())
    }
}
