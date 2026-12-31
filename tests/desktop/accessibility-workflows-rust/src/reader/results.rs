use super::*;

impl Harness {
    pub(super) fn record(
        &mut self,
        tool: &std::path::Path,
        events: &Arc<Mutex<Vec<Value>>>,
        fixture: &std::path::Path,
        checks: &mut Vec<String>,
    ) -> Result<Vec<String>> {
        let utterances = self.utterances(tool)?;
        save(
            &self.opt.output.join("initial-speech.json"),
            &json!({"state":self.reader_state(fixture)?,"utterances":utterances,
                    "events":events.lock().map_err(|_| "Event lock")?.clone()}),
        )?;
        ensure(
            utterances.iter().any(|v| v.contains("Sentinel Alpha"))
                && utterances.iter().any(|v| v.contains("Sentinel Beta")),
            "No owned result speech",
        )?;
        checks.push("real Orca speech from production owned search".into());
        Ok(utterances)
    }
}

impl Harness {
    pub(super) fn ordered_speech(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
    ) -> Result<(Vec<Value>, [&'static str; 9], Vec<usize>)> {
        let accepted = self.speech_messages(tool, protocol)?;
        let ordered = [
            "Sentinel Alpha",
            "Sentinel Beta",
            "Expand stack",
            "Sentinel Orchard",
            "Sentinel Harbour",
            "Restart confirmation",
            "Cancel",
            "Restart button",
            "Simulated restart failure",
        ];
        let positions: Vec<usize> = ordered
            .iter()
            .map(|needle| {
                accepted
                    .iter()
                    .position(|message| {
                        message["plainText"]
                            .as_str()
                            .is_some_and(|v| v.contains(needle))
                            && message["events"]
                                .as_array()
                                .is_some_and(|items| items.contains(&json!("BEGIN")))
                    })
                    .ok_or_else(|| fail(format!("Missing begun speech: {needle}")))
            })
            .collect::<Result<_>>()?;
        ensure(
            positions.windows(2).all(|v| v[0] <= v[1]),
            "Reader transcript out of order",
        )?;
        Ok((accepted, ordered, positions))
    }
}

impl Harness {
    pub(super) fn await_transport(
        &mut self,
        tool: &std::path::Path,
        protocol: &std::path::Path,
        accepted: &[Value],
        positions: &[usize],
    ) -> Result<()> {
        wait("reader transport completed selected utterances", || {
            let messages = self.speech_messages(tool, protocol)?;
            Ok(positions
                .iter()
                .all(|index| {
                    let id = &accepted[*index]["id"];
                    messages
                        .iter()
                        .filter(|message| &message["id"] == id)
                        .all(|message| {
                            message["events"].as_array().is_some_and(|v| {
                                v.contains(&json!("END")) || v.contains(&json!("CANCELED"))
                            })
                        })
                })
                .then_some(()))
        })?;
        Ok(())
    }
}

impl Harness {
    pub(super) fn finish_events(
        &mut self,
        events: &Arc<Mutex<Vec<Value>>>,
        event_stop: &Arc<AtomicBool>,
        event_handle: thread::JoinHandle<()>,
        checks: &mut Vec<String>,
    ) -> Result<Vec<Value>> {
        event_stop.store(true, Ordering::Relaxed);
        event_handle.join().map_err(|_| "Event capture panicked")?;
        let captured = events.lock().map_err(|_| "Event lock")?.clone();
        save(&self.opt.output.join("events.json"), &json!(captured))?;
        ensure(
            captured.iter().any(|event| {
                event["member"] == "Announcement"
                    && event["arguments"]
                        .as_str()
                        .is_some_and(|v| v.contains("Simulated restart failure"))
            }),
            "Timestamped announcement event missing",
        )?;
        checks.push("ordered reader transcript has real accepted begin/end speech and timestamped announcement event"
                .into());
        Ok(captured)
    }
}

impl Harness {
    pub(super) fn result(
        &mut self,
        live: &std::path::Path,
        live_before: &Option<u64>,
        tool: &std::path::Path,
        fixture: &std::path::Path,
        protocol: &std::path::Path,
        checks: &mut Vec<String>,
        utterances: &[String],
        ordered: &[&'static str; 9],
        positions: &[usize],
        captured: &[Value],
    ) -> Result<()> {
        save(
            &self.opt.output.join("transcript.json"),
            &json!(self.speech_messages(tool, protocol)?),
        )?;
        save(
            &self.opt.output.join("final-state.json"),
            &self.reader_state(fixture)?,
        )?;
        save(
            &self.opt.output.join("result.json"),
            &json!({"passed":true,"checks":checks,"utterances":utterances,"orderedSentinels":ordered,
                    "positions":positions,"events":captured}),
        )?;
        self.call(&[
            tool.display().to_string(),
            "retire".into(),
            self.opt.output.display().to_string(),
        ])?;
        let live_after = fs::metadata(live).ok().map(|v| v.ino());
        ensure(
            *live_before == live_after,
            "Live accessibility socket changed",
        )?;
        Ok(())
    }
}
