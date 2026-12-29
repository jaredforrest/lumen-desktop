use super::*;
impl State {
    pub fn window(&self, id: usize) -> Result<&Window> {
        self.windows[id]
            .as_ref()
            .ok_or_else(|| "missing window".into())
    }
    fn create(&mut self, q: &Handle, id: usize, title: &str, app: &str) -> Result<()> {
        if self.windows[id].is_some() {
            std::process::exit(9);
        }
        let surface = self
            .compositor
            .as_ref()
            .ok_or("missing compositor")?
            .create_surface(q, ());
        let xdg = self
            .wm
            .as_ref()
            .ok_or("missing XDG shell")?
            .get_xdg_surface(&surface, q, id);
        let top = xdg.get_toplevel(q, ());
        top.set_title(title.into());
        top.set_app_id(app.into());
        self.windows[id] = Some(Window { surface, xdg, top });
        Ok(())
    }
    pub fn close(&mut self, id: usize) {
        if id == 2
            && let Some(dialog) = self.dialog.take()
        {
            dialog.destroy();
        }
        if let Some(row) = self.windows[id].take() {
            row.top.destroy();
            row.xdg.destroy();
            row.surface.destroy();
        }
    }
    pub fn relationship_window(&mut self, q: &Handle, id: usize) -> Result<()> {
        let app = match id {
            3 => "org.example.Other",
            2 => "org.example.Utility",
            _ => "org.example.Editor",
        };
        self.create(q, id, &format!("Relationship {id}"), app)?;
        let row = self.window(id)?;
        if id == 2 {
            row.top.set_parent(self.windows[0].as_ref().map(|r| &r.top));
        }
        row.surface.commit();
        Ok(())
    }
    pub fn constraint_window(&mut self, q: &Handle, mode: Option<&str>) -> Result<()> {
        self.create(q, 0, "Constraint fixture", "constraint-test")?;
        let row = self.window(0)?;
        match mode {
            Some("fixed") => {
                row.top.set_min_size(400, 300);
                row.top.set_max_size(400, 300);
            }
            Some("bounded") => {
                row.top.set_min_size(200, 100);
                row.top.set_max_size(500, 1000);
            }
            _ => (),
        }
        row.surface.commit();
        Ok(())
    }
    pub fn transient(&mut self, q: &Handle, fixed: bool) -> Result<()> {
        if self.windows[0].is_none() || self.windows[1].is_some() {
            return Ok(());
        }
        self.create(q, 1, "Transient fixture", "constraint-dialog")?;
        let row = self.window(1)?;
        row.top.set_parent(Some(&self.window(0)?.top));
        if fixed {
            row.top.set_min_size(200, 150);
            row.top.set_max_size(200, 150);
        }
        row.xdg.set_window_geometry(0, 0, 200, 150);
        row.surface.commit();
        Ok(())
    }
}
