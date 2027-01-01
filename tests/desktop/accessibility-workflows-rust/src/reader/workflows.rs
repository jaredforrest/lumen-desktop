use super::*;

impl Harness {
    pub(super) fn setup_accessibility(&mut self) -> Result<PathBuf> {
        let source = self.reader_assets()?;
        self.reader_env()?;
        Ok(source)
    }
}

impl Harness {
    pub(super) fn install_reader(
        &mut self,
        tools: &ReaderTools,
        source: &std::path::Path,
    ) -> Result<(Value, PathBuf)> {
        let ReaderTools {
            tool,
            orca,
            dispatcher,
            schema_compiler,
            reader_command,
            ..
        } = tools;
        let speech = self.start_speech(tool, dispatcher)?;
        self.schemas(orca, schema_compiler)?;
        let (modal, fixture) = self.prepare_reader(reader_command, source)?;
        self.manifest(tools, source, &modal, &fixture)?;
        Ok((speech, fixture))
    }
}

impl Harness {
    pub(super) fn run_reader(
        &mut self,
        orca: &std::path::Path,
        speech: &Value,
        fixture: &std::path::Path,
    ) -> Result<(u32, Connection, PathBuf)> {
        let (orca_pid, session) = self.start_orca(orca)?;
        self.await_listener(orca_pid, &session)?;
        let protocol = self.launch_reader(speech, fixture)?;
        Ok((orca_pid, session, protocol))
    }
}

impl Harness {
    pub(super) fn exercise_input(
        &mut self,
        tool: &std::path::Path,
        reader_command: &Option<PathBuf>,
        lock_client: &Option<PathBuf>,
        fixture: &std::path::Path,
        protocol: &std::path::Path,
    ) -> Result<Vec<String>> {
        self.keyboard_focus(fixture)?;
        let (a11y, alpha) = self.focus_results(tool, protocol)?;
        let mut checks =
            vec!["physical search focus speaks results in traversal order".to_string()];
        let (query, caret, selected) = self.query_selection(fixture, &a11y)?;
        self.test_commands(
            CommandTools {
                tool,
                reader_command,
                lock_client,
                protocol,
            },
            &a11y,
            &mut checks,
            (&query, caret),
        )?;
        self.check_refresh(fixture, &mut checks, &query, caret, &selected)?;
        self.check_removed(fixture, &alpha, &mut checks)?;
        self.check_idle(tool, protocol, &mut checks)?;
        self.open_stack(tool, fixture, protocol, &a11y)?;
        self.second_item(tool, protocol, &a11y, &mut checks)?;
        self.open_modal(tool, fixture, protocol)?;
        self.await_error(tool, fixture, protocol)?;
        self.check_continuation(tool, protocol, &a11y, &mut checks)?;
        self.return_to_search(tool, fixture, protocol, &mut checks, &query)?;
        self.test_lock(reader_command, lock_client, &mut checks)?;
        Ok(checks)
    }
}

impl Harness {
    pub(super) fn finish_reader(
        &mut self,
        run: ReaderRun<'_>,
        Capture {
            events,
            event_stop,
            event_handle,
        }: Capture<'_>,
        orca_pid: u32,
        checks: &mut Vec<String>,
    ) -> Result<()> {
        let orca = self.processes.iter_mut()
            .find(|child| child.0.id() == orca_pid)
            .ok_or_else(|| fail("Orca child missing"))?;
        ensure(
            crate::child_group::signal(&mut orca.0, libc::SIGTERM),
            "Cannot stop the owned Orca session",
        )?;
        let ReaderRun {
            tool,
            fixture,
            protocol,
            ..
        } = run;
        let utterances = self.record(tool, events, fixture, checks)?;
        let (accepted, ordered, positions) = self.ordered_speech(tool, protocol)?;
        self.await_transport(tool, protocol, &accepted, &positions)?;
        let captured = self.finish_events(events, event_stop, event_handle, checks)?;
        self.result(
            run,
            checks,
            Transcript {
                utterances: &utterances,
                ordered: &ordered,
                positions: &positions,
                captured: &captured,
            },
        )?;
        Ok(())
    }
}
