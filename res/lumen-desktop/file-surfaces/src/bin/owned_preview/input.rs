use super::{HashSet, PreviewSession, Value, json};

#[derive(Default)]
pub(super) struct Window {
    seen: HashSet<u64>,
    highest: u64,
}
impl Window {
    pub(super) fn parse(
        &mut self,
        line: Option<Vec<u8>>,
        session: &PreviewSession,
    ) -> Result<(u64, Value), Value> {
        let invalid = || json!({"error":"Invalid preview request"});
        let request: Value =
            serde_json::from_slice(&line.ok_or_else(invalid)?).map_err(|_| invalid())?;
        let id = request["id"].as_u64().ok_or_else(invalid)?;
        if !request.is_object()
            || !(1..=9_007_199_254_740_991).contains(&id)
            || request["generation"] != session.requests.generation()
        {
            return Err(invalid());
        }
        if self.seen.contains(&id) || id <= self.highest.saturating_sub(128) {
            return Err(
                json!({"id":id,"action":request["action"],"generation":session.requests.generation(),
                        "reason":"invalid_request","error":"This request identity was retired"}),
            );
        }
        self.highest = self.highest.max(id);
        self.seen
            .retain(|old| *old > self.highest.saturating_sub(128));
        self.seen.insert(id);
        Ok((id, request))
    }
}
