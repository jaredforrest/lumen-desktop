use super::{EditableExt, EntryExt, PopoverExt, Rc, Viewer, WidgetExt};
pub(super) fn keys(viewer: &Rc<Viewer>) {
    let weak = Rc::downgrade(&viewer);
    viewer.window.connect_key_press_event(move |_, event| {
        let Some(viewer) = weak.upgrade() else {
            return gtk::glib::Propagation::Proceed;
        };
        handle(&viewer, event)
    });
}
fn handle(viewer: &Rc<Viewer>, event: &gtk::gdk::EventKey) -> gtk::glib::Propagation {
    match event.keyval() {
        gtk::gdk::keys::constants::Escape => {
            if let Some(popover) = viewer
                .popover
                .borrow()
                .as_ref()
                .filter(|popover| popover.is_visible())
            {
                popover.popdown();
            } else {
                viewer.close();
            }
            gtk::glib::Propagation::Stop
        }
        gtk::gdk::keys::constants::Return | gtk::gdk::keys::constants::KP_Enter
            if viewer.bridge.is_some() =>
        {
            if let Some((_, item)) = viewer.focused_choice() {
                viewer.choose(&item, false);
            } else {
                viewer.choose_first();
            }
            gtk::glib::Propagation::Stop
        }
        gtk::gdk::keys::constants::BackSpace if viewer.bridge.is_some() => {
            let mut value = viewer.search.text().to_string();
            value.pop();
            viewer.search.set_text(&value);
            gtk::glib::Propagation::Stop
        }
        gtk::gdk::keys::constants::Down if viewer.search.has_focus() => {
            if let Some(button) = viewer.first_button.borrow().as_ref() {
                button.grab_focus();
            }
            gtk::glib::Propagation::Stop
        }
        _ => navigation(viewer, event),
    }
}
fn navigation(viewer: &Rc<Viewer>, event: &gtk::gdk::EventKey) -> gtk::glib::Propagation {
    match event.keyval() {
        gtk::gdk::keys::constants::Menu => {
            if let Some((button, item)) = viewer.focused_choice() {
                viewer.options(&button, &item);
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        }
        gtk::gdk::keys::constants::F10
            if event.state().contains(gtk::gdk::ModifierType::SHIFT_MASK) =>
        {
            if let Some((button, item)) = viewer.focused_choice() {
                viewer.options(&button, &item);
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        }
        gtk::gdk::keys::constants::Left
        | gtk::gdk::keys::constants::Right
        | gtk::gdk::keys::constants::Up
        | gtk::gdk::keys::constants::Down
            if viewer.focused_choice().is_some() =>
        {
            viewer.move_choice(event.keyval());
            gtk::glib::Propagation::Stop
        }
        gtk::gdk::keys::constants::f | gtk::gdk::keys::constants::F
            if event.state().contains(gtk::gdk::ModifierType::CONTROL_MASK) =>
        {
            viewer.search.grab_focus();
            viewer.search.select_region(0, -1);
            gtk::glib::Propagation::Stop
        }
        _ => type_text(viewer, event),
    }
}
fn type_text(viewer: &Rc<Viewer>, event: &gtk::gdk::EventKey) -> gtk::glib::Propagation {
    let blocked = gtk::gdk::ModifierType::CONTROL_MASK
        | gtk::gdk::ModifierType::MOD1_MASK
        | gtk::gdk::ModifierType::SUPER_MASK;
    if viewer.bridge.is_some() && !event.state().intersects(blocked) {
        if let Some(ch) = event.keyval().to_unicode().filter(|ch| !ch.is_control()) {
            let value = format!("{}{}", viewer.search.text(), ch);
            viewer.search.set_text(&value);
            viewer.search.set_position(-1);
            return gtk::glib::Propagation::Stop;
        }
    }
    gtk::glib::Propagation::Proceed
}
