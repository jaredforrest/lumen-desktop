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
        let changed = {
            let mut state = self.0.lock().unwrap();
            let mut entry = state.entry(table, resource)?;
            state
                .calls
                .push(json!(["SetPermission", table, resource, app, values]));
            if state.ignore {
                None
            } else {
                entry.insert(app.into(), values);
                state
                    .tables
                    .get_mut(table)
                    .unwrap()
                    .insert(resource.into(), entry.clone().into_iter().collect());
                Some(entry)
            }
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

    async fn delete_permission(
        &self,
        table: &str,
        resource: &str,
        app: &str,
        #[zbus(signal_emitter)] context: SignalEmitter<'_>,
    ) -> Result<(), ProviderError> {
        let changed = {
            let mut state = self.0.lock().unwrap();
            if state.version < 2 {
                return Err(ProviderError::UnknownMethod("Not supported".into()));
            }
            let mut entry = state.entry(table, resource)?;
            state
                .calls
                .push(json!(["DeletePermission", table, resource, app]));
            if state.ignore {
                None
            } else {
                entry.remove(app);
                state
                    .tables
                    .get_mut(table)
                    .unwrap()
                    .insert(resource.into(), entry.clone().into_iter().collect());
                Some(entry)
            }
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
