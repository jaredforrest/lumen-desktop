use super::{BufRead, HashSet, PreviewSession, Value, io, json};
pub(super) fn next_line(input: &mut impl BufRead) -> io::Result<Option<Option<Vec<u8>>>> {
    let mut bytes = Vec::new();
    let mut oversized = false;
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            return if bytes.is_empty() && !oversized {
                Ok(None)
            } else {
                Ok(Some((!oversized).then_some(bytes)))
            };
        }
        let count = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |index| index + 1);
        let ended = available[count - 1] == b'\n';
        if bytes.len() + count > 32_769 {
            oversized = true;
        }
        if !oversized {
            bytes.extend_from_slice(&available[..count]);
        }
        input.consume(count);
        if ended {
            return Ok(Some((!oversized).then_some(bytes)));
        }
    }
}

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
        let id = request["id"].as_u64();
        if !request.is_object()
            || id.is_none_or(|id| id == 0 || id > 9_007_199_254_740_991)
            || request["generation"] != session.requests.generation()
        {
            return Err(invalid());
        }
        let id = id.unwrap();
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
