use super::*;

impl Client {
    fn map_window(&mut self, action: &str, index: usize, window: Window) -> Result<()> {
        match action {
            "map" => {
                self.connection.map_window(window)?;
            }
            "unmap" => {
                self.connection.unmap_window(window)?;
            }
            "destroy" => {
                self.connection.destroy_window(window)?;
                self.windows[index] = 0;
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

impl Client {
    pub(super) fn command(&mut self, line: &str) -> Result<bool> {
        let mut parts = line.split_whitespace();
        let Some(action) = parts.next() else {
            return Ok(false);
        };
        let index = parts.next().unwrap_or("0").parse::<usize>()?;
        let value = parts.next().unwrap_or("0").parse::<u32>()?;
        if index >= 4 || action == "exit" {
            return Ok(false);
        }
        let window = self.windows[index];
        if action == "new" {
            if window != 0 {
                return Ok(false);
            }
            self.create(index)?;
        } else if window == 0 {
            return Ok(false);
        } else {
            if !self.dispatch(index, window, action, value)? {
                return Ok(false);
            }
        }
        self.connection.flush()?;
        self.connection.get_input_focus()?.reply()?;
        self.serial += 1;
        self.status()?;
        Ok(true)
    }
    fn dispatch(&mut self, index: usize, window: Window, action: &str, value: u32) -> Result<bool> {
        match action {
            "map" | "unmap" | "destroy" => self.map_window(action, index, window)?,

            "parent" => self.parent(window, value)?,
            "pid" => {
                self.connection.change_property32(
                    PropMode::REPLACE,
                    window,
                    self.atoms.pid,
                    AtomEnum::CARDINAL,
                    &[value],
                )?;
            }
            "override" => self.override_redirect(index, window, value)?,
            "property" => self.modal(window, value)?,
            "modal" | "fullscreen" => self.state_message(window, action, value)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn parent(&self, window: Window, value: u32) -> Result<()> {
        if value != 0 {
            self.connection.change_property32(
                PropMode::REPLACE,
                window,
                self.atoms.transient,
                AtomEnum::WINDOW,
                &[value],
            )?;
        } else {
            self.connection
                .delete_property(window, self.atoms.transient)?;
        }
        Ok(())
    }
    fn override_redirect(&self, index: usize, window: Window, value: u32) -> Result<()> {
        self.connection.change_window_attributes(
            window,
            &ChangeWindowAttributesAux::new().override_redirect(value),
        )?;
        self.connection.configure_window(
            window,
            &ConfigureWindowAux::new().x((80 + index * 40 + usize::from(value != 0)) as i32),
        )?;
        Ok(())
    }
    fn modal(&self, window: Window, value: u32) -> Result<()> {
        if value != 0 {
            self.connection.change_property32(
                PropMode::REPLACE,
                window,
                self.atoms.state,
                AtomEnum::ATOM,
                &[self.atoms.modal],
            )?;
        } else {
            self.connection.delete_property(window, self.atoms.state)?;
        }
        Ok(())
    }
    fn state_message(&self, window: Window, action: &str, value: u32) -> Result<()> {
        let atom = if action == "modal" {
            self.atoms.modal
        } else {
            self.atoms.fullscreen
        };
        let message = ClientMessageEvent::new(
            32,
            window,
            self.atoms.state,
            [u32::from(value != 0), atom, 0, 1, 0],
        );
        self.connection.send_event(
            false,
            self.screen.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            message,
        )?;
        Ok(())
    }
}
