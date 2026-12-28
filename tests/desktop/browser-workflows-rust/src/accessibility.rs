//! Absolute observation budgets for a private AT-SPI provider.
use crate::{Result, fail};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::time::Duration;

pub const CALL_CAP_SECONDS: f64 = 0.5;
pub const OBSERVATION_SECONDS: f64 = 5.0;
pub const MAX_OWNERS: usize = 256;
pub const MAX_OWNER_BYTES: usize = 1024 * 1024;
pub const MAX_NODES: usize = 2048;
pub const MAX_ANCESTORS: usize = 48;
pub const MAX_TREE_BYTES: usize = 4 * 1024 * 1024;
fn budget_error() -> Box<dyn std::error::Error + Send + Sync> {
    fail("Private accessibility observation exceeded its budget")
}
pub fn bounded_call<T>(
    clock: &mut impl FnMut() -> f64,
    deadline: Option<f64>,
    method: impl FnOnce(Duration) -> Result<T>,
) -> Result<T> {
    let remaining = deadline.map(|end| end - clock());
    if remaining.is_some_and(|time| time <= 0.0) {
        return Err(budget_error());
    }
    let timeout =
        Duration::from_secs_f64(remaining.unwrap_or(CALL_CAP_SECONDS).min(CALL_CAP_SECONDS));
    let value = method(timeout)?;
    if deadline.is_some_and(|end| clock() > end) {
        return Err(budget_error());
    }
    Ok(value)
}
pub trait Provider {
    fn list_names(&mut self, timeout: Duration) -> Result<Vec<String>>;
    fn pid(&mut self, owner: &str, timeout: Duration) -> Result<u32>;
    fn describe(&mut self, reference: &(String, String), timeout: Duration) -> Result<Value>;
    fn children(
        &mut self,
        reference: &(String, String),
        timeout: Duration,
    ) -> Result<Vec<(String, String)>>;
}
pub struct Observer<P, C> {
    pub provider: P,
    pub clock: C,
}
impl<P: Provider, C: FnMut() -> f64> Observer<P, C> {
    pub fn diagnostics(&mut self) -> Result<Vec<Value>> {
        let deadline = (self.clock)() + OBSERVATION_SECONDS;
        let names = bounded_call(&mut self.clock, Some(deadline), |timeout| {
            self.provider.list_names(timeout)
        })?;
        if names.len() > MAX_OWNERS {
            return Err(fail(
                "Private accessibility owner list exceeds count budget",
            ));
        }
        let mut rows = Vec::new();
        for owner in names {
            if !owner.starts_with(':') {
                continue;
            }
            let row = match bounded_call(&mut self.clock, Some(deadline), |timeout| {
                self.provider.pid(&owner, timeout)
            }) {
                Ok(pid) => json!({"owner":owner,"pid":pid}),
                Err(error) => json!({"owner":owner,"unavailable":error.to_string()}),
            };
            rows.push(row);
            if (self.clock)() > deadline {
                return Err(budget_error());
            }
            if serde_json::to_vec(&rows)?.len() > MAX_OWNER_BYTES {
                return Err(fail(
                    "Private accessibility owner records exceed byte budget",
                ));
            }
        }
        Ok(rows)
    }
    pub fn snapshot(&mut self) -> Result<Vec<Value>> {
        let deadline = (self.clock)() + OBSERVATION_SECONDS;
        let mut pending = VecDeque::from([(
            (
                "org.a11y.atspi.Registry".into(),
                "/org/a11y/atspi/accessible/root".into(),
            ),
            Vec::<Value>::new(),
        )]);
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        while let Some((reference, parents)) = pending.pop_front() {
            if rows.len() >= MAX_NODES || (self.clock)() > deadline {
                return Err(budget_error());
            }
            if reference.1 == "/org/a11y/atspi/null" || !seen.insert(reference.clone()) {
                continue;
            }
            match bounded_call(&mut self.clock, Some(deadline), |timeout| {
                self.provider.describe(&reference, timeout)
            }) {
                Ok(mut row) => {
                    row["ancestors"] = json!(parents);
                    rows.push(row.clone());
                    if parents.len() >= MAX_ANCESTORS {
                        return Err(fail("Private accessibility ancestry exceeds budget"));
                    }
                    let children = bounded_call(&mut self.clock, Some(deadline), |timeout| {
                        self.provider.children(&reference, timeout)
                    })?;
                    let mut next = parents;
                    next.push(
                        json!({"reference":row["reference"],"name":row["name"],"role":row["role"]}),
                    );
                    pending.extend(children.into_iter().map(|child| (child, next.clone())));
                }
                Err(error) => rows.push(
                    json!({"reference":[reference.0,reference.1],"unavailable":error.to_string()}),
                ),
            }
            if (self.clock)() > deadline {
                return Err(budget_error());
            }
            if serde_json::to_vec(&rows)?.len() > MAX_TREE_BYTES {
                return Err(fail("Private accessibility snapshot exceeds byte budget"));
            }
        }
        Ok(rows)
    }
}

#[cfg(test)]
#[path = "accessibility/tests.rs"]
mod tests;
