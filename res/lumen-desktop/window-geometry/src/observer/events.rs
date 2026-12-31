use super::{
    Duration, Instant, Observer, Read, Result, Row, State, UnixStream, Value, execute, fingerprint,
    integer, json, owned_emit, owned_geometry, receive,
};
impl Observer<'_> {
    pub(super) fn input(&self, state: &mut State) -> Result<bool> {
        let pending = &mut state.pending;
        let mut chunk = [0_u8; 65536];
        let count = std::io::stdin()
            .read(&mut chunk)
            .map_err(|e| e.to_string())?;
        if count == 0 {
            return Ok(false);
        }
        pending.extend_from_slice(&chunk[..count]);
        if pending.len() > 65536 {
            return Err("Owned geometry request exceeds supported size".into());
        }
        while let Some(index) = state.pending.iter().position(|byte| *byte == b'\n') {
            let line = state.pending.drain(..=index).collect::<Vec<_>>();
            let outcome = self.fit_request(state, &line);
            let args = self.args;
            match outcome {
                Ok(result) => owned_emit(args, json!({"fitted":true,"result":result})),
                Err(error) => owned_emit(args, json!({"fitted":true,"error":error})),
            }
        }
        Ok(true)
    }
    fn fit_request(&self, state: &mut State, line: &[u8]) -> Result<Value> {
        let Self { args, captured, .. } = *self;
        let request: Value = serde_json::from_slice(&line).map_err(|e| e.to_string())?;
        if request["action"] != "fit" || !request.is_object() {
            return Err("Invalid owned geometry operation".into());
        }
        let mut fit_args = args.clone();
        fit_args.container = captured;
        fit_args.outer_width = integer(&request["width"], "width", 1)?;
        fit_args.outer_height = integer(&request["height"], "height", 1)?;
        fit_args.min_width = integer(&request["minimumWidth"], "minimumWidth", 1)?;
        fit_args.min_height = integer(&request["minimumHeight"], "minimumHeight", 1)?;
        fit_args.preferred = Some((
            integer(&request["preferredWidth"], "preferredWidth", 1)?,
            integer(&request["preferredHeight"], "preferredHeight", 1)?,
        ));
        let result = execute(&fit_args)?;
        let (tree, row) = self.current()?;
        let now = fingerprint(&tree, &row);
        if result["changed"] == true {
            state.previous = now;
            state.capture = None;
        }
        state.armed = true;
        Ok(result)
    }
    pub(super) fn geometry(&self, events: &mut UnixStream, state: &mut State) -> Result<()> {
        let Self {
            args,
            owner,
            captured,
            ..
        } = *self;
        let (kind, event) = receive(events)?;
        if !matches!(kind, 0x8000_0003 | 0x8000_0001) || !event.is_object() {
            return Err("Invalid native geometry event".into());
        }
        let (tree, row) = self.current()?;
        let now = fingerprint(&tree, &row);
        let previous_area = state.previous.as_ref().map(|value| &value["area"]);
        let current_area = now.as_ref().map(|value| &value["area"]);
        if current_area != previous_area {
            state.previous = now.clone();
            state.capture = None;
            owned_emit(
                args,
                json!({"changed":true,"container":captured,"pid":owner,"app":args.app,"title":args.title}),
            );
        } else if now != state.previous {
            state.previous = now.clone();
        }
        self.arm(state, &row, now, &event)
    }
    fn arm(&self, state: &mut State, row: &Row, now: Option<Value>, event: &Value) -> Result<()> {
        let Self {
            supported,
            captured,
            ..
        } = *self;
        if state.armed
            && supported
            && owned_geometry::enabled()
            && now.is_some()
            && event["change"] == "lumen_geometry"
            && event["container"]["id"] == captured
        {
            let output = now.as_ref().unwrap()["area"]["output"]
                .as_str()
                .unwrap_or("");
            if let Some(placement) = owned_geometry::observed(&row, output)? {
                state.capture = Some((
                    placement,
                    now.unwrap(),
                    Instant::now() + Duration::from_millis(200),
                ));
            }
        }
        Ok(())
    }
}
