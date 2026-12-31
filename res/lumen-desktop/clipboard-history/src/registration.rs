use super::{History, Result, Value, WARNING, atomic, fs, json, process_identity, read_json};
impl History {
    pub fn observer_status(&self) -> Option<Value> {
        let value = read_json(&self.runtime.join("observer.json"), 1024)
            .ok()
            .flatten()?;
        let object = value.as_object()?;
        if object.len() != 4
            || !["supervisor", "observer", "ready", "epoch"]
                .iter()
                .all(|key| object.contains_key(*key))
            || !object["ready"].is_boolean()
            || !object["epoch"].is_string()
        {
            return None;
        }
        for key in ["supervisor", "observer"] {
            let info = object[key].as_object()?;
            if info.len() != 2 || !info["pid"].is_u64() || !info["start"].is_u64() {
                return None;
            }
        }
        Some(value)
    }

    pub fn collecting(&self) -> bool {
        let Some(value) = self.observer_status() else {
            return false;
        };
        if value["ready"] != true
            || self
                .barrier()
                .ok()
                .and_then(|barrier| barrier["epoch"].as_str().map(str::to_owned))
                .as_deref()
                != value["epoch"].as_str()
        {
            return false;
        }
        ["supervisor", "observer"].iter().all(|key| {
            value[*key]["pid"]
                .as_u64()
                .and_then(|pid| process_identity(pid as u32))
                .as_ref()
                == Some(&value[*key])
        })
    }

    pub fn publish_observer(
        &self,
        supervisor: &Value,
        observer: &Value,
        ready: bool,
        epoch: &str,
    ) -> Result<()> {
        self.locked(|| {
            atomic(
                &self.runtime.join("observer.json"),
                &json!({"supervisor":supervisor,"observer":observer,"ready":ready,"epoch":epoch}),
            )
        })
    }

    pub fn retire_observer(&self, supervisor: &Value) -> Result<()> {
        self.locked(|| {
            if self
                .observer_status()
                .is_some_and(|value| value["supervisor"] == *supervisor)
            {
                match fs::remove_file(self.runtime.join("observer.json")) {
                    Ok(()) => (),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                    Err(error) => return Err(error.to_string()),
                }
            }
            Ok(())
        })
    }

    pub fn await_observer(&self) -> bool {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while self.enabled() && !self.collecting() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        self.collecting()
    }

    pub fn status(&self) -> Result<Value> {
        let enabled = self.enabled();
        Ok(
            json!({"enabled":enabled,"collecting":enabled && self.collecting(),"warning":WARNING,"entries":[],
                    "retentionSeconds":self.retention,"maxItems":self.limit,"ephemeral":true}),
        )
    }
}
