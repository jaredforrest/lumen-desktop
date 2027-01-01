use super::*;

impl State {
    pub(super) fn window(
        &mut self,
        qh: &QueueHandle<Self>,
        id: usize,
        WindowOptions { fixed, modal }: WindowOptions,
        app: &str,
    ) -> Result<()> {
        let surface = self
            .compositor
            .as_ref()
            .ok_or("compositor")?
            .create_surface(qh, ());
        let xdg = self
            .wm
            .as_ref()
            .ok_or("xdg shell")?
            .get_xdg_surface(&surface, qh, id);
        let top = xdg.get_toplevel(qh, id);
        top.set_app_id(app.into());
        top.set_title(format!("Projection protocol {id}"));
        if fixed {
            top.set_min_size(400, 300);
            top.set_max_size(400, 300);
        }
        if id > 0 {
            top.set_parent(Some(&self.rows[id - 1].top));
            let dialog = self
                .dialogs
                .as_ref()
                .ok_or("dialog protocol")?
                .get_xdg_dialog(&top, qh, ());
            if modal {
                dialog.set_modal();
            }
            self.dialog = Some(dialog);
        }
        surface.commit();
        self.rows.push(Row { surface, xdg, top });
        Ok(())
    }
}

impl State {
    pub(super) fn request_output(&self, command: &str) -> Result<()> {
        let name = command
            .strip_prefix("fullscreen ")
            .ok_or("output request")?;
        let output = self
            .outputs
            .iter()
            .find(|(_, _, n)| n.as_deref() == Some(name))
            .ok_or("Requested actual output unavailable")?;
        self.rows[0].top.set_fullscreen(Some(&output.1));
        Ok(())
    }
}

impl State {
    pub(super) fn dialog(&mut self, qh: &QueueHandle<Self>, command: &str) -> Result<()> {
        if self.rows.len() != 1 {
            return Err("Dialog already exists".into());
        }
        self.window(
            qh,
            1,
            WindowOptions {
                fixed: false,
                modal: command == "modal",
            },
            if command == "owned-utility" {
                "org.example.ProjectionUtility"
            } else {
                "org.example.ProjectionProtocol"
            },
        )?;
        Ok(())
    }
}

impl State {
    pub(super) fn destroy_dialog(&mut self) -> Result<()> {
        if self.rows.len() != 2 {
            return Err("No owned dialog".into());
        }
        if let Some(dialog) = self.dialog.take() {
            dialog.destroy();
        }
        let row = self.rows.pop().ok_or("Dialog row")?;
        row.top.destroy();
        row.xdg.destroy();
        row.surface.destroy();
        Ok(())
    }
}

impl State {
    fn relationship(&mut self, qh: &QueueHandle<Self>, command: &str) -> Result<bool> {
        match command {
            "extend" => {
                if self.rows.len() >= 16 {
                    return Err("Ordinary chain extension is bounded at16 views".into());
                }
                self.window(
                    qh,
                    self.rows.len(),
                    WindowOptions::default(),
                    "org.example.ProjectionProtocol",
                )?;
            }
            "extend17" => {
                if self.rows.len() != 16 {
                    return Err("Overflow witness requires exact16 views".into());
                }
                self.window(
                    qh,
                    16,
                    WindowOptions::default(),
                    "org.example.ProjectionProtocol",
                )?;
            }
            "unparent" => {
                if self.rows.len() != 2 {
                    return Err("Unparent requires one child".into());
                }
                self.rows[1].top.set_parent(None);
            }
            "unmodal" => {
                self.destroy_dialog()?;
            }
            "quit" => return Ok(false),
            _ => return Err("Unknown bounded protocol command".into()),
        }
        Ok(true)
    }
}

impl State {
    pub(super) fn command(&mut self, qh: &QueueHandle<Self>, command: &str) -> Result<bool> {
        match command {
            "fullscreen none" => self.rows[0].top.set_fullscreen(None),
            "fullscreen HEADLESS-1" | "fullscreen HEADLESS-2" => {
                self.request_output(command)?;
            }
            "unfullscreen" => self.rows[0].top.unset_fullscreen(),
            "modal" | "owned" | "owned-utility" => {
                self.dialog(qh, command)?;
            }
            _ => return self.relationship(qh, command),
        }
        Ok(true)
    }
}
