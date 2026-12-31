use super::{Duration, Instant, Metadata, Path, PreviewRequests, Unavailable, invalid};
impl<I, V> PreviewRequests<I, V>
where
    I: Fn(&Path, &Metadata) -> Result<String, String> + Send + Sync,
    V: Fn(&Path, &str) -> Result<(), String> + Send + Sync,
{
    pub fn retire(
        &self,
        request_ids: &[u64],
        keep_source: Option<&str>,
        timeout: Duration,
        wait: bool,
    ) -> Result<(), Unavailable> {
        let mut leases = Vec::new();
        {
            let mut state = self.state.lock().unwrap();
            for request_id in request_ids {
                let Some(job) = state.jobs.get_mut(request_id) else {
                    continue;
                };
                leases.push((*request_id, job.lease.clone()));
                if job.retired {
                    continue;
                }
                job.retired = true;
                let source_key = job.source.clone();
                let lease = job.lease.clone();
                if let Some(key) = source_key {
                    if let Some(source) = state.sources.get_mut(&key) {
                        source.owners.remove(request_id);
                    }
                    if Some(key.as_str()) == keep_source {
                        state.reserved.insert(key.clone());
                    } else {
                        state.reserved.remove(&key);
                    }
                    Self::drop_source(&mut state, &self.resources, &key);
                }
                self.resources.release(&lease);
            }
        }
        if !wait {
            return Ok(());
        }
        let deadline = Instant::now() + timeout;
        for (request_id, lease) in leases {
            if !self
                .resources
                .wait_released(&lease, deadline.saturating_duration_since(Instant::now()))
            {
                return Err(invalid(
                    "Preview retirement is still waiting for its worker",
                ));
            }
            let mut state = self.state.lock().unwrap();
            if state
                .jobs
                .get(&request_id)
                .is_some_and(|job| job.lease == lease)
            {
                state.jobs.remove(&request_id);
            }
        }
        Ok(())
    }

    pub fn close(&self) -> Result<(), Unavailable> {
        self.resources.close()?;
        let mut state = self.state.lock().unwrap();
        state.jobs.clear();
        state.sources.clear();
        state.reserved.clear();
        Ok(())
    }
}
