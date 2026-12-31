use super::{HashSet, History, MAX_BYTES, Result, Value, atomic, json, read_json};

fn validate<'a>(row: &'a Value, ids: &mut HashSet<&'a str>) -> Result<()> {
    let object = row
        .as_object()
        .filter(|row| {
            row.len() == 4
                && ["id", "text", "timestamp", "created_monotonic"]
                    .iter()
                    .all(|key| row.contains_key(*key))
        })
        .ok_or("Invalid history row")?;
    let id = object["id"].as_str().ok_or("Invalid history identity")?;
    if id.len() != 32
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        || !ids.insert(id)
    {
        return Err("Invalid history identity".into());
    }
    let text = object["text"].as_str().ok_or("Invalid history text")?;
    if text.is_empty() || text.contains('\0') || text.len() > MAX_BYTES {
        return Err("Invalid history text".into());
    }
    for key in ["timestamp", "created_monotonic"] {
        if !object[key]
            .as_f64()
            .is_some_and(|value| value.is_finite() && value >= 0.0)
        {
            return Err("Invalid history time".into());
        }
    }
    Ok(())
}
impl History {
    pub fn entries(&self, include_expired: bool) -> Result<Vec<Value>> {
        let max = ((MAX_BYTES * 6 + 1024) * self.limit) as u64;
        let Some(value) = read_json(&self.data, max)? else {
            return Ok(Vec::new());
        };
        let rows = value
            .as_array()
            .filter(|rows| rows.len() <= self.limit)
            .ok_or("Invalid history data")?;
        let mut ids = HashSet::new();
        for row in rows {
            validate(row, &mut ids)?;
        }
        let now = (self.now)();
        Ok(rows
            .iter()
            .filter(|row| {
                include_expired || {
                    let age = now - row["created_monotonic"].as_f64().unwrap_or(f64::INFINITY);
                    age >= 0.0 && age < self.retention as f64
                }
            })
            .take(self.limit)
            .cloned()
            .collect())
    }

    pub fn prune(&self) -> Result<usize> {
        self.locked(|| {
            let raw = self.entries(true)?;
            let now = (self.now)();
            let items = if self.enabled() {
                raw.iter()
                    .filter(|row| {
                        let age = now - row["created_monotonic"].as_f64().unwrap_or(f64::INFINITY);
                        age >= 0.0 && age < self.retention as f64
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            if items != raw {
                atomic(&self.data, &json!(items))?;
            }
            Ok(items.len())
        })
    }
}
