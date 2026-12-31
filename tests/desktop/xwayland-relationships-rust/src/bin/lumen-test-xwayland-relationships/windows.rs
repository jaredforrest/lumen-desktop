use super::*;

impl Client {
    pub(super) fn create(&mut self, index: usize) -> Result<()> {
        let window = self.connection.generate_id()?;
        self.windows[index] = window;
        self.connection.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            self.screen.root,
            (80 + index * 40) as i16,
            (100 + index * 35) as i16,
            320,
            220,
            0,
            WindowClass::INPUT_OUTPUT,
            self.screen.root_visual,
            &CreateWindowAux::new()
                .background_pixel(self.screen.white_pixel)
                .event_mask(
                    EventMask::EXPOSURE
                        | EventMask::KEY_PRESS
                        | EventMask::STRUCTURE_NOTIFY
                        | EventMask::PROPERTY_CHANGE,
                ),
        )?;
        self.connection.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            format!("Synthetic X11 {} {index}", self.label).as_bytes(),
        )?;
        self.connection.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"fixture\0org.example.Relationships\0",
        )?;
        self.connection.change_property32(
            PropMode::REPLACE,
            window,
            self.atoms.protocols,
            AtomEnum::ATOM,
            &[self.atoms.delete],
        )?;
        Ok(())
    }
    pub(super) fn status(&self) -> Result<()> {
        let mut windows = Vec::new();
        for (index, &window) in self.windows.iter().enumerate() {
            let attributes = if window != 0 {
                self.connection.get_window_attributes(window)?.reply().ok()
            } else {
                None
            };
            let states = if window != 0 {
                self.connection
                    .get_property(false, window, self.atoms.state, AtomEnum::ATOM, 0, 128)?
                    .reply()
                    .ok()
            } else {
                None
            };
            let fullscreen = states
                .as_ref()
                .and_then(|s| s.value32())
                .is_some_and(|mut atoms| atoms.any(|a| a == self.atoms.fullscreen));
            windows.push(json!({"id":window,"keys":self.keys[index],"mapState":attributes.as_ref().map_or(-1,
                        |a|u8::from(a.map_state) as i32),"overrideRedirect":attributes.as_ref().map_or(-1,
                        |a|i32::from(a.override_redirect)),"fullscreen":fullscreen,
                        "stateUpdates":self.updates[index]}));
        }
        println!(
            "{}",
            json!({"serial":self.serial,"pid":std::process::id(),"xres":self.xres,"windows":windows})
        );
        io::stdout().flush()?;
        Ok(())
    }
}

impl Atoms {
    pub(super) fn load(connection: &RustConnection) -> Result<Self> {
        let atom = |name: &str| -> Result<Atom> {
            Ok(connection
                .intern_atom(false, name.as_bytes())?
                .reply()?
                .atom)
        };
        let atoms = Atoms {
            transient: atom("WM_TRANSIENT_FOR")?,
            state: atom("_NET_WM_STATE")?,
            modal: atom("_NET_WM_STATE_MODAL")?,
            fullscreen: atom("_NET_WM_STATE_FULLSCREEN")?,
            pid: atom("_NET_WM_PID")?,
            protocols: atom("WM_PROTOCOLS")?,
            delete: atom("WM_DELETE_WINDOW")?,
        };
        Ok(atoms)
    }
}
