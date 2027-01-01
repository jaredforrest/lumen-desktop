use super::{
    Cast, Cell, Duration, GtkWindowExt, Rc, ToGlibPtr, Value, Viewer, WidgetExt, json, save_state,
    target,
};
impl Viewer {
    pub(super) fn synthesize_focus(&self) {
        let Some(gdk_window) = self.window.window() else {
            return;
        };
        let event = gtk::gdk::Event::new(gtk::gdk::EventType::FocusChange);
        // SAFETY: this fresh FocusChange event owns its union payload. Give it a full window
        // reference for GDK to release with the event after synchronous delivery.
        unsafe {
            let raw: *mut gtk::gdk::ffi::GdkEvent = event.to_glib_none().0;
            (*raw).focus_change.window = gdk_window.to_glib_full();
            (*raw).focus_change.send_event = 1;
            (*raw).focus_change.in_ = 1;
        }
        self.window.event(&event);
    }

    pub(super) fn close(&self) {
        if let Some(bridge) = self.bridge.as_ref() {
            bridge.hide();
        }
        self.window.close();
    }

    fn caret_target(&self) -> Option<&serde_json::Value> {
        self.target.as_ref().filter(|_| self.bridge.is_some())
    }
    pub(super) fn toggle_expanded(self: &Rc<Self>) {
        let expanded = !self.expanded.get();
        self.expanded.set(expanded);
        self.state.borrow_mut()["expanded"] = json!(expanded);
        let _ = save_state(&self.state_path, &self.state.borrow());
        let dimensions = target::viewer_dimensions(self.caret_target(), expanded);
        self.sidebar.set_no_show_all(!dimensions.sidebar);
        self.details.set_no_show_all(!dimensions.details);
        self.sidebar.set_visible(dimensions.sidebar);
        self.details.set_visible(dimensions.details);
        if expanded {
            self.show_expanded_panes();
        }
        self.window.resize(dimensions.width, dimensions.height);
        self.render();
        if self.bridge.is_none() {
            self.reposition();
        }
    }

    pub(super) fn show_expanded_panes(&self) {
        if self.sidebar.is_visible() {
            self.sidebar.show_all();
        }
        if self.details.is_visible() {
            self.details.show_all();
        }
    }

    pub(super) fn reposition(self: &Rc<Self>) {
        let dimensions = target::viewer_dimensions(self.caret_target(), self.expanded.get());
        let (width, height) = (dimensions.width, dimensions.height);
        if let Err(error) = target::position_window(width, height) {
            eprintln!("Viewer placement: {error}");
        }
        let weak = Rc::downgrade(self);
        let attempts = Rc::new(Cell::new(0));
        gtk::glib::timeout_add_local(Duration::from_millis(10), move || {
            let Some(viewer) = weak.upgrade() else {
                return gtk::glib::ControlFlow::Break;
            };
            if !viewer.window.is_visible() {
                return gtk::glib::ControlFlow::Break;
            };
            match target::reveal_window(width, height) {
                Ok(true) => gtk::glib::ControlFlow::Break,
                Ok(false) => {
                    attempts.set(attempts.get() + 1);
                    if attempts.get() < 200 {
                        gtk::glib::ControlFlow::Continue
                    } else {
                        gtk::glib::ControlFlow::Break
                    }
                }
                Err(error) => {
                    eprintln!("Viewer placement: {error}");
                    gtk::glib::ControlFlow::Break
                }
            }
        });
    }

    pub(super) fn focused_choice(&self) -> Option<(gtk::Button, Value)> {
        let focus = self.window.focused_widget()?;
        self.buttons
            .borrow()
            .iter()
            .find(|(button, _)| focus == button.clone().upcast::<gtk::Widget>())
            .cloned()
    }

    pub(super) fn move_choice(&self, key: gtk::gdk::keys::Key) {
        let Some(focus) = self.window.focused_widget() else {
            return;
        };
        let buttons = self.buttons.borrow();
        let Some(index) = buttons
            .iter()
            .position(|(button, _)| focus == button.clone().upcast::<gtk::Widget>())
        else {
            return;
        };
        if key == gtk::gdk::keys::constants::Up && index < 8 {
            self.search.grab_focus();
            return;
        }
        let next = match key {
            gtk::gdk::keys::constants::Left => index.saturating_sub(1),
            gtk::gdk::keys::constants::Right => (index + 1).min(buttons.len() - 1),
            gtk::gdk::keys::constants::Up => index.saturating_sub(8),
            _ => (index + 8).min(buttons.len() - 1),
        };
        buttons[next].0.grab_focus();
    }
}
