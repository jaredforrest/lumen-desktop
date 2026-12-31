use super::{
    Bridge, Duration, GtkWindowExt, ObjectType, Rc, Slot, Viewer, WidgetExt, WidgetExtManual,
    target,
};
pub(super) fn connect(
    viewer: &Rc<Viewer>,
    native: bool,
    bridge: &Option<Rc<Bridge>>,
    daemon_slot: &Option<Slot>,
) {
    let weak = Rc::downgrade(&viewer);
    viewer.window.connect_focus_out_event(move |_, _| {
        let weak = weak.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(150), move || {
            let Some(viewer) = weak.upgrade() else { return };
            if viewer.native || viewer.choosing.get() || viewer.window.is_active() {
                return;
            }
            if viewer
                .popover
                .borrow()
                .as_ref()
                .is_some_and(|popover| popover.is_visible())
            {
                return;
            }
            viewer.close();
        });
        gtk::glib::Propagation::Proceed
    });
    if native {
        attach(viewer, bridge.as_ref().unwrap());
    } else {
        let weak = Rc::downgrade(&viewer);
        viewer.window.connect_map_event(move |_, _| {
            let weak = weak.clone();
            gtk::glib::timeout_add_local_once(Duration::from_millis(50), move || {
                if let Some(viewer) = weak.upgrade() {
                    viewer.reposition();
                }
            });
            gtk::glib::Propagation::Proceed
        });
    }
    if let Some(slot) = daemon_slot.clone() {
        viewer.window.connect_destroy(move |_| {
            *slot.borrow_mut() = None;
        });
    } else {
        viewer.window.connect_destroy(|_| gtk::main_quit());
    }
}
pub(super) fn show(
    viewer: &Rc<Viewer>,
    native: bool,
    dimensions: target::Dimensions,
    daemon_slot: Option<Slot>,
) {
    viewer.sidebar.set_no_show_all(!dimensions.sidebar);
    viewer.details.set_no_show_all(!dimensions.details);
    viewer.sidebar.set_visible(dimensions.sidebar);
    viewer.details.set_visible(dimensions.details);
    viewer.render();
    if native {
        viewer.window.set_opacity(0.0);
    }
    viewer.window.show_all();
    viewer.search.grab_focus();
    if native {
        viewer.synthesize_focus();
        let weak = Rc::downgrade(&viewer);
        gtk::glib::timeout_add_local_once(Duration::from_millis(120), move || {
            let Some(viewer) = weak.upgrade() else { return };
            let Some(bridge) = viewer.bridge.as_ref() else {
                return;
            };
            if bridge.positioned() {
                viewer.window.set_opacity(1.0);
                return;
            }
            let Some(slot) = daemon_slot else {
                viewer.close();
                return;
            };
            let data = viewer.data.clone();
            let state_path = viewer.state_path.clone();
            let target = viewer.target.clone();
            let bridge = viewer.bridge.clone();
            viewer.close();
            let fallback = Viewer::new(data, state_path, target, Some(slot.clone()), bridge, true);
            *slot.borrow_mut() = Some(fallback);
        });
    }
}
fn attach(viewer: &Rc<Viewer>, bridge: &Rc<Bridge>) {
    let input = bridge.clone();
    let weak = Rc::downgrade(&viewer);
    viewer.window.connect_realize(move |window| {
        if !input.attach(window.as_ptr() as *mut _) {
            let weak = weak.clone();
            gtk::glib::idle_add_local_once(move || {
                if let Some(viewer) = weak.upgrade() {
                    viewer.close();
                }
            });
        }
    });
    let input = bridge.clone();
    viewer.window.connect_unrealize(move |_| input.hide());
    let input = bridge.clone();
    viewer.window.connect_destroy(move |_| input.hide());
}
