use super::*;

impl Client {
    fn destroy(&mut self, target: Window) -> Result<()> {
        for window in &mut self.windows {
            if *window == target {
                self.connection.destroy_window(*window)?;
                *window = 0;
            }
        }
        self.connection.flush()?;
        self.status()?;
        Ok(())
    }
}

impl Client {
    pub(super) fn events(&mut self) -> Result<bool> {
        loop {
            let event = match self.connection.poll_for_event() {
                Ok(Some(event)) => event,
                Ok(None) => return Ok(true),
                Err(_) => return Ok(false),
            };
            self.handle(event)?;
        }
    }
    fn handle(&mut self, event: Event) -> Result<()> {
        match event {
            Event::KeyPress(key) => {
                for (index, &window) in self.windows.iter().enumerate() {
                    if window == key.event {
                        self.keys[index] += 1;
                    }
                }
                self.status()?;
            }
            Event::PropertyNotify(property) if property.atom == self.atoms.state => {
                for (index, &window) in self.windows.iter().enumerate() {
                    if window == property.window {
                        self.updates[index] += 1;
                    }
                }
                self.status()?;
            }
            Event::ClientMessage(message)
                if message.type_ == self.atoms.protocols
                    && message.data.as_data32()[0] == self.atoms.delete =>
            {
                self.destroy(message.window)?;
            }
            _ => {}
        }
        Ok(())
    }
}
