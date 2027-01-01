use super::{
    Bridge, DirBuilderExt, Map, Path, PathBuf, ProfileResult, Value, atomic, fs,
    ini_read, ini_write, json, load, merge, object, partition, symlink,
};
pub(super) struct Roots {
    pub(super) profile: PathBuf,
    pub(super) state: PathBuf,
    pub(super) cache: PathBuf,
}

impl Bridge {
    pub(super) fn new(
        app: &str,
        policies: Value,
        fields: Value,
        roots: Roots,
        cache_fields: Value,
    ) -> Self {
        Self {
            app: app.into(),
            policies,
            fields,
            cache_fields,
            profile: roots.profile,
            state: roots.state.join(app),
            cache: roots.cache.join(app),
        }
    }

    pub(super) fn read_native(&self, path: &Path) -> ProfileResult<Value> {
        if self.app == "prism" {
            ini_read(path)
        } else {
            load(path)
        }
    }

    fn cache_defaults(&self, name: &str) -> Value {
        self.cache_fields
            .get(name)
            .filter(|value| value.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}))
    }

    pub(super) fn write_native(&self, path: &Path, value: &Value) -> ProfileResult<()> {
        if self.app == "prism" {
            ini_write(path, value)
        } else {
            atomic(path, value)
        }
    }

    fn split(&self, name: &str, value: &Value) -> ProfileResult<(Value, Value, Value)> {
        let mut defaults = object(&self.fields[name])?.clone();
        defaults.extend(object(&self.cache_defaults(name))?.clone());
        let (proposed, working) =
            partition(value, &self.policies[name], &Value::Object(defaults), "")?;
        let mut state = Map::new();
        let mut cache = Map::new();
        for (key, value) in object(&working)? {
            if self.fields[name].get(key).is_some() {
                state.insert(key.clone(), value.clone());
            }
            if self.cache_defaults(name).get(key).is_some() {
                cache.insert(key.clone(), value.clone());
            }
        }
        Ok((proposed, Value::Object(state), Value::Object(cache)))
    }

    fn link_projection(&self, name: &str) -> ProfileResult<()> {
        let path = self.profile.join(name);
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.profile)
            .map_err(|error| error.to_string())?;
        let temporary = self.profile.join(format!(".{name}.projection"));
        if temporary.exists() || temporary.is_symlink() {
            fs::remove_file(&temporary).map_err(|error| error.to_string())?;
        }
        symlink(self.cache.join(name), &temporary).map_err(|error| error.to_string())?;
        fs::rename(temporary, path).map_err(|error| error.to_string())?;
        Ok(())
    }

    fn prepared_values(&self) -> ProfileResult<(Map<String, Value>, Map<String, Value>)> {
        let mut records = Map::new();
        let mut derived = Map::new();
        for name in object(&self.policies)?.keys() {
            let prior = self.read_native(&self.profile.join(name))?;
            let (_, native_state, native_cache) = self.split(name, &prior)?;
            let retained = load(&self.state.join(name))?;
            partition(&retained, &json!({}), &self.fields[name], "")?;
            records.insert(
                name.clone(),
                merge(&[&self.fields[name], &retained, &native_state])?,
            );
            derived.insert(
                name.clone(),
                merge(&[
                    &self.cache_defaults(name),
                    &load(&self.cache.join(format!("{name}.derived")))?,
                    &native_cache,
                ])?,
            );
        }
        Ok((records, derived))
    }
    pub(super) fn prepare(&self) -> ProfileResult<()> {
        let (records, derived) = self.prepared_values()?;
        for (name, policy) in object(&self.policies)? {
            atomic(&self.state.join(name), &records[name])?;
            atomic(&self.cache.join(format!("{name}.derived")), &derived[name])?;
            self.write_native(
                &self.cache.join(name),
                &merge(&[&derived[name], &records[name], policy])?,
            )?;
            self.link_projection(name)?;
        }
        Ok(())
    }

    pub(super) fn collect(&self) -> ProfileResult<Value> {
        let mut proposed = Map::new();
        let mut records = Map::new();
        let mut derived = Map::new();
        for (name, policy) in object(&self.policies)? {
            let path = self.profile.join(name);
            if !path.exists() {
                proposed.insert(name.clone(), policy.clone());
                continue;
            }
            let native = self.read_native(&path)?;
            match self.split(name, &native) {
                Ok((preferences, state, cache)) => {
                    proposed.insert(name.clone(), preferences);
                    records.insert(name.clone(), state);
                    derived.insert(name.clone(), cache);
                }
                Err(error) => {
                    atomic(
                        &self.state.join("unclassified-profile-draft.json"),
                        &json!({"file":name,"status":"needs-classification","native":native}),
                    )?;
                    let known: Map<String, Value> = object(&native)?
                        .iter()
                        .filter(|(key, _)| self.fields[name].get(*key).is_some())
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect();
                    atomic(&self.state.join(name), &Value::Object(known))?;
                    return Err(error);
                }
            }
        }
        for (name, state) in records {
            atomic(&self.state.join(name), &state)?;
        }
        for (name, cache) in derived {
            atomic(&self.cache.join(format!("{name}.derived")), &cache)?;
        }
        Ok(Value::Object(proposed))
    }

    pub(super) fn project(&self, policies: &Value) -> ProfileResult<()> {
        for (name, policy) in object(policies)? {
            self.write_native(
                &self.cache.join(name),
                &merge(&[
                    &self.cache_defaults(name),
                    &load(&self.cache.join(format!("{name}.derived")))?,
                    &load(&self.state.join(name))?,
                    policy,
                ])?,
            )?;
            self.link_projection(name)?;
        }
        Ok(())
    }
}
