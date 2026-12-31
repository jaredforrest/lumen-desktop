use super::{
    AtkObjectExt, BoxExt, ButtonExt, ContainerExt, FlowBoxExt, LabelExt, PopoverExt, Rc,
    ScrolledWindowExt, StyleContextExt, Value, Viewer, WidgetExt, base_key,
};
impl Viewer {
    pub(super) fn options(self: &Rc<Self>, button: &gtk::Button, item: &Value) {
        if let Some(previous) = self.popover.borrow_mut().take() {
            previous.popdown();
        }
        let popover = gtk::Popover::new(Some(button));
        popover.set_widget_name("character-options");
        popover.set_position(gtk::PositionType::Top);
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
        box_.set_margin_top(10);
        box_.set_margin_bottom(10);
        box_.set_margin_start(10);
        box_.set_margin_end(10);
        let title = gtk::Label::new(item["name"].as_str());
        title.set_line_wrap(true);
        title.set_max_width_chars(28);
        box_.pack_start(&title, false, false, 0);
        self.add_variants(item, &box_);
        let saved = self.state.borrow()["favorites"]
            .as_array()
            .is_some_and(|items| items.contains(&item["text"]));
        let favorite = gtk::Button::with_label(if saved {
            "Remove from Favourites"
        } else {
            "Add to Favourites"
        });
        let weak = Rc::downgrade(self);
        let selected = item.clone();
        favorite.connect_clicked(move |_| {
            if let Some(viewer) = weak.upgrade() {
                viewer.toggle_favorite(&selected);
            }
        });
        box_.pack_start(&favorite, false, false, 0);
        let copy = gtk::Button::with_label("Copy");
        let weak = Rc::downgrade(self);
        let selected = item.clone();
        copy.connect_clicked(move |_| {
            if let Some(viewer) = weak.upgrade() {
                viewer.choose(&selected, true);
            }
        });
        box_.pack_start(&copy, false, false, 0);
        popover.add(&box_);
        popover.show_all();
        popover.popup();
        *self.popover.borrow_mut() = Some(popover);
    }
    fn add_variants(self: &Rc<Self>, item: &Value, box_: &gtk::Box) {
        if let Some(variants) =
            self.data["variants"][base_key(item["text"].as_str().unwrap_or(""))].as_array()
        {
            if variants.len() > 1 {
                let tones = gtk::FlowBox::new();
                tones.set_min_children_per_line(6);
                tones.set_max_children_per_line(6);
                tones.set_selection_mode(gtk::SelectionMode::None);
                for variant in variants {
                    self.add_option(&tones, variant);
                }
                let scroll =
                    gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
                scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
                scroll.set_min_content_width(228);
                scroll.set_min_content_height(((variants.len() + 5) / 6 * 40).min(190) as i32);
                scroll.set_max_content_height(190);
                scroll.add(&tones);
                box_.pack_start(&scroll, false, false, 0);
            }
        }
    }
    pub(super) fn add_option(self: &Rc<Self>, tones: &gtk::FlowBox, variant: &Value) {
        let choice = gtk::Button::with_label(variant["text"].as_str().unwrap_or(""));
        choice.style_context().add_class("emoji");
        choice.set_tooltip_text(variant["name"].as_str());
        if let (Some(accessible), Some(name)) = (choice.accessible(), variant["name"].as_str()) {
            accessible.set_name(name);
        }
        let weak = Rc::downgrade(self);
        let variant = variant.clone();
        choice.connect_clicked(move |_| {
            if let Some(viewer) = weak.upgrade() {
                viewer.choose_tone(&variant);
            }
        });
        tones.add(&choice);
    }
}
