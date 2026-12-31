use super::{
    AtkObjectExt, BoxExt, ButtonExt, ContainerExt, EntryExt, Rc, SearchEntryExt, StyleContextExt,
    Viewer, WidgetExt,
};
pub(super) fn categories(viewer: &Rc<Viewer>, side_items: &gtk::Box, toolbar: &gtk::Box) {
    sidebar(viewer, side_items);
    for (section, icon) in [
        ("Recent", "emoji-recent"),
        ("Favorites", "starred"),
        ("Smileys & People", "emoji-people"),
        ("Animals & Nature", "emoji-nature"),
        ("Food & Drink", "emoji-food"),
        ("Activities", "emoji-activities"),
        ("Travel & Places", "emoji-travel"),
        ("Objects", "emoji-objects"),
        ("Symbols", "emoji-symbols"),
        ("Flags", "emoji-flags"),
    ] {
        let button = gtk::ToggleButton::new();
        button.add(&gtk::Image::from_icon_name(
            Some(&format!("{icon}-symbolic")),
            gtk::IconSize::Menu,
        ));
        button.style_context().add_class("category");
        button.set_tooltip_text(Some(section));
        if let Some(accessible) = button.accessible() {
            accessible.set_name(section);
        }
        let weak = Rc::downgrade(&viewer);
        button.connect_clicked(move |_| {
            if let Some(viewer) = weak.upgrade() {
                *viewer.section.borrow_mut() = section.into();
                viewer.search.set_text("");
                viewer.render();
            }
        });
        viewer
            .categories
            .borrow_mut()
            .push((section.into(), button.clone()));
        toolbar.pack_start(&button, true, true, 0);
    }
}
pub(super) fn buttons(viewer: &Rc<Viewer>, expand: &gtk::Button) {
    let weak = Rc::downgrade(&viewer);
    viewer.search.connect_search_changed(move |_| {
        if let Some(viewer) = weak.upgrade() {
            viewer.render();
        }
    });
    let weak = Rc::downgrade(&viewer);
    expand.connect_clicked(move |_| {
        if let Some(viewer) = weak.upgrade() {
            viewer.toggle_expanded();
        }
    });
    let weak = Rc::downgrade(&viewer);
    viewer.insert_button.connect_clicked(move |_| {
        if let Some(viewer) = weak.upgrade() {
            if let Some(item) = viewer.selected.borrow().clone() {
                viewer.choose(&item, false);
            }
        }
    });
    let weak = Rc::downgrade(&viewer);
    viewer.copy_button.connect_clicked(move |_| {
        if let Some(viewer) = weak.upgrade() {
            if let Some(item) = viewer.selected.borrow().clone() {
                viewer.choose(&item, true);
            }
        }
    });
    let weak = Rc::downgrade(&viewer);
    viewer.favorite_button.connect_clicked(move |_| {
        if let Some(viewer) = weak.upgrade() {
            if let Some(item) = viewer.selected.borrow().clone() {
                viewer.toggle_favorite(&item);
            }
        }
    });
    let weak = Rc::downgrade(&viewer);
    viewer.search.connect_activate(move |_| {
        if let Some(viewer) = weak.upgrade() {
            viewer.choose_first();
        }
    });
}
fn sidebar(viewer: &Rc<Viewer>, side_items: &gtk::Box) {
    for section in [
        "Recent",
        "Favorites",
        "Smileys & People",
        "Animals & Nature",
        "Food & Drink",
        "Activities",
        "Travel & Places",
        "Objects",
        "Symbols",
        "Flags",
        "Arrows",
        "Currency Symbols",
        "Latin",
        "Letterlike Symbols",
        "Maths Symbols",
        "Punctuation",
    ] {
        let button = gtk::Button::with_label(section);
        let weak = Rc::downgrade(&viewer);
        button.connect_clicked(move |_| {
            if let Some(viewer) = weak.upgrade() {
                *viewer.section.borrow_mut() = section.into();
                viewer.search.set_text("");
                viewer.render();
            }
        });
        viewer
            .sidebar_buttons
            .borrow_mut()
            .push((section.into(), button.clone()));
        side_items.pack_start(&button, false, false, 0);
    }
}
