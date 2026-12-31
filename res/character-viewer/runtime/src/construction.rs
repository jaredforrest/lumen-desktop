use super::{
    AtkObjectExt, BoxExt, Bridge, Cell, ContainerExt, EntryExt, FlowBoxExt, GtkWindowExt, LabelExt,
    PathBuf, Rc, RefCell, ScrolledWindowExt, Slot, StyleContextExt, Value, Viewer, WidgetExt,
    controls, events, lifecycle, load_state, target,
};
impl Viewer {
    pub(super) fn new(
        data: Value,
        state_path: PathBuf,
        target: Option<Value>,
        daemon_slot: Option<Slot>,
        bridge: Option<Rc<Bridge>>,
        force_window: bool,
    ) -> Rc<Self> {
        let native = !force_window && bridge.as_ref().is_some_and(|bridge| bridge.active());
        let generation = bridge.as_ref().map_or(0, |bridge| bridge.epoch());
        let state = load_state(&state_path);
        let expanded = state["expanded"].as_bool().unwrap_or(false);
        let dimensions = target::viewer_dimensions(target.as_ref(), expanded, native);
        let (window, outer, search, expand) = header(&dimensions);
        let (content, sidebar, side_items, sections, empty, scroll) = contents();
        let panel = details(&content, &outer);
        let viewer = Rc::new(Self {
            window,
            data,
            state: RefCell::new(state),
            state_path,
            section: RefCell::new("Recent".into()),
            expanded: Cell::new(expanded),
            search,
            scroll,
            empty,
            sections,
            categories: RefCell::new(Vec::new()),
            sidebar_buttons: RefCell::new(Vec::new()),
            sidebar,
            details: panel.details,
            preview: panel.preview,
            name: panel.name,
            code: panel.code,
            insert_button: panel.insert_button,
            copy_button: panel.copy_button,
            favorite_button: panel.favorite_button,
            tones: panel.tones,
            selected: RefCell::new(None),
            first_button: RefCell::new(None),
            buttons: RefCell::new(Vec::new()),
            popover: RefCell::new(None),
            target,
            bridge: bridge.clone(),
            native,
            generation,
            choosing: Cell::new(false),
        });
        controls::categories(&viewer, &side_items, &panel.toolbar);
        controls::buttons(&viewer, &expand);
        events::keys(&viewer);
        lifecycle::connect(&viewer, native, &bridge, &daemon_slot);
        lifecycle::show(&viewer, native, dimensions, daemon_slot);
        viewer
    }
}
fn header(
    dimensions: &target::Dimensions,
) -> (gtk::Window, gtk::Box, gtk::SearchEntry, gtk::Button) {
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Emoji & Symbols");
    window.set_decorated(false);
    window.set_resizable(false);
    window.set_type_hint(gtk::gdk::WindowTypeHint::Dialog);
    if let Some(visual) =
        gtk::prelude::WidgetExt::screen(&window).and_then(|screen| screen.rgba_visual())
    {
        window.set_visual(Some(&visual));
    }
    window.set_default_size(dimensions.width, dimensions.height);
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 6);
    outer.set_widget_name("panel");
    window.add(&outer);
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.set_margin_start(12);
    header.set_margin_end(12);
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search"));
    header.pack_start(&search, true, true, 0);
    let expand = gtk::Button::new();
    expand.add(&gtk::Image::from_icon_name(
        Some("character-viewer-symbolic"),
        gtk::IconSize::Menu,
    ));
    expand.set_tooltip_text(Some("Expand / collapse Character Viewer"));
    if let Some(accessible) = expand.accessible() {
        accessible.set_name("Expand / collapse Character Viewer");
    }
    header.pack_start(&expand, false, false, 0);
    outer.pack_start(&header, false, false, 8);
    (window, outer, search, expand)
}
fn contents() -> (
    gtk::Box,
    gtk::ScrolledWindow,
    gtk::Box,
    gtk::Box,
    gtk::Label,
    gtk::ScrolledWindow,
) {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let sidebar = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    sidebar.style_context().add_class("sidebar");
    sidebar.set_size_request(166, -1);
    let side_items = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar.add(&side_items);
    content.pack_start(&sidebar, false, false, 0);
    let grid_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    grid_box.set_margin_start(10);
    grid_box.set_margin_end(10);
    let scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroll.set_size_request(330, 272);
    scroll.set_min_content_width(330);
    scroll.set_max_content_width(330);
    scroll.set_propagate_natural_width(false);
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let sections = gtk::Box::new(gtk::Orientation::Vertical, 10);
    scroll.add(&sections);
    grid_box.pack_start(&scroll, true, true, 0);
    let empty = gtk::Label::new(Some("No characters found"));
    empty.set_margin_top(24);
    empty.set_margin_bottom(24);
    empty.set_no_show_all(true);
    scroll.set_no_show_all(true);
    grid_box.pack_start(&empty, false, false, 0);
    content.pack_start(&grid_box, true, true, 0);
    (content, sidebar, side_items, sections, empty, scroll)
}

struct Details {
    details: gtk::Box,
    preview: gtk::Label,
    name: gtk::Label,
    code: gtk::Label,
    insert_button: gtk::Button,
    copy_button: gtk::Button,
    favorite_button: gtk::Button,
    tones: gtk::FlowBox,
    toolbar: gtk::Box,
}
fn details(content: &gtk::Box, outer: &gtk::Box) -> Details {
    let details = gtk::Box::new(gtk::Orientation::Vertical, 8);
    details.set_size_request(170, -1);
    details.style_context().add_class("details");
    let preview = gtk::Label::new(None);
    let name = gtk::Label::new(Some("Select a character"));
    preview.style_context().add_class("preview");
    name.style_context().add_class("detail-name");
    details.pack_start(&preview, false, false, 8);
    details.pack_start(&name, false, false, 0);
    let code = gtk::Label::new(None);
    code.set_selectable(true);
    code.style_context().add_class("hint");
    details.pack_start(&code, false, false, 0);
    let tones = gtk::FlowBox::new();
    tones.set_max_children_per_line(6);
    tones.set_selection_mode(gtk::SelectionMode::None);
    details.pack_start(&tones, false, false, 0);
    let insert_button = gtk::Button::with_label("Insert");
    let copy_button = gtk::Button::with_label("Copy");
    let favorite_button = gtk::Button::with_label("Add to Favourites");
    for button in [&insert_button, &copy_button, &favorite_button] {
        button.style_context().add_class("action");
        button.set_sensitive(false);
        details.pack_start(button, false, false, 0);
    }
    content.pack_start(&details, false, false, 0);
    outer.pack_start(content, true, true, 0);
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    toolbar.set_homogeneous(true);
    toolbar.style_context().add_class("toolbar");
    outer.pack_start(&toolbar, false, false, 0);
    Details {
        details,
        preview,
        name,
        code,
        insert_button,
        copy_button,
        favorite_button,
        tones,
        toolbar,
    }
}
