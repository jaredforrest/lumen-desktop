use super::*;
impl Fixture {
    pub(super) fn state_events(&self) -> Result<Vec<Value>> {
        let path = self.output("state-events.jsonl");
        if !path.exists() {
            return Ok(vec![]);
        }
        Ok(fs::read_to_string(path)?
            .lines()
            .filter_map(|s| serde_json::from_str(s).ok())
            .collect())
    }
    pub(super) fn observe(&self, event_bus: &Connection) -> Result<()> {
        let event_file = self.output("state-events.jsonl");
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.a11y.atspi.Event.Object")?
            .member("StateChanged")?
            .build();
        let mut signals =
            zbus::blocking::MessageIterator::for_match_rule(rule, &event_bus, Some(256))?;
        thread::spawn(move || {
            for msg in &mut signals {
                if let Ok(msg) = msg {
                    Self::record(msg, &event_file);
                }
            }
        });
        Ok(())
    }
    fn record(msg: zbus::Message, event_file: &Path) {
        if let Ok(body) = msg.body().deserialize::<zbus::zvariant::Structure>() {
            let fields = body.fields();
            if fields.len() >= 2 {
                let detail = String::try_from(fields[0].try_clone().unwrap());
                let value = i32::try_from(fields[1].try_clone().unwrap());
                if let (Ok(detail), Ok(value)) = (detail, value) {
                    if let Ok(mut log) = OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&event_file)
                    {
                        let _ = writeln!(log, "{}", json!({"detail":detail,"value":value}));
                    }
                }
            }
        }
    }
}
