use super::{
    AdjustmentExt, AtkObjectExt, BoxExt, ButtonExt, ContainerExt, EntryExt, FlowBoxExt, LabelExt,
    Rc, ScrolledWindowExt, StyleContextExt, ToggleButtonExt, Value, Viewer, WidgetExt,
    render_sections,
};
impl Viewer {
    pub(super) fn render(self: &Rc<Self>) {
        let selected_section = self.section.borrow().clone();
        let no_query = self.search.text().trim().is_empty();
        for (name, button) in self.categories.borrow().iter() {
            button.set_active(no_query && *name == selected_section);
        }
        for (name, button) in self.sidebar_buttons.borrow().iter() {
            if no_query && *name == selected_section {
                button.set_state_flags(gtk::StateFlags::CHECKED, false);
            } else {
                button.unset_state_flags(gtk::StateFlags::CHECKED);
            }
        }
        for child in self.sections.children() {
            self.sections.remove(&child);
        }
        *self.first_button.borrow_mut() = None;
        self.buttons.borrow_mut().clear();
        let data = render_sections(
            &self.data,
            &self.state.borrow(),
            &self.section.borrow(),
            &self.search.text(),
            self.expanded.get(),
        );
        if let Some(groups) = data.as_array() {
            for group in groups {
                let heading = gtk::Label::new(group["title"].as_str());
                heading.set_xalign(0.0);
                heading.style_context().add_class("heading");
                self.sections.pack_start(&heading, false, false, 0);
                let flow = gtk::FlowBox::new();
                flow.set_max_children_per_line(8);
                flow.set_min_children_per_line(1);
                if let Some(items) = group["items"].as_array() {
                    for item in items {
                        self.add_choice(&flow, item);
                    }
                }
                self.sections.pack_start(&flow, false, false, 0);
            }
        }
        self.sections.show_all();
        self.mark_selected();
    }
    fn mark_selected(&self) {
        if self.expanded.get() {
            if let Some(selected) = self.selected.borrow().as_ref() {
                if let Some((button, _)) = self
                    .buttons
                    .borrow()
                    .iter()
                    .find(|(_, item)| item["text"] == selected["text"])
                {
                    button.style_context().add_class("selected");
                }
            }
        }
        let has_results = !self.buttons.borrow().is_empty();
        self.empty
            .set_text(if self.search.text().trim().is_empty() {
                "Add favourites from a character’s options"
            } else {
                "No characters found"
            });
        self.empty.set_visible(!has_results);
        self.scroll.set_visible(has_results);
        self.scroll.vadjustment().set_value(0.0);
    }

    pub(super) fn add_choice(self: &Rc<Self>, flow: &gtk::FlowBox, item: &Value) {
        let button = gtk::Button::with_label(item["text"].as_str().unwrap_or(""));
        button.style_context().add_class(if item["symbol"] == true {
            "character"
        } else {
            "emoji"
        });
        button.set_tooltip_text(item["name"].as_str());
        if let (Some(accessible), Some(name)) = (button.accessible(), item["name"].as_str()) {
            accessible.set_name(name);
        }
        let first_missing = self.first_button.borrow().is_none();
        if first_missing {
            *self.first_button.borrow_mut() = Some(button.clone());
        }
        self.buttons
            .borrow_mut()
            .push((button.clone(), item.clone()));
        let weak = Rc::downgrade(self);
        let choice = item.clone();
        button.connect_clicked(move |_| {
            if let Some(viewer) = weak.upgrade() {
                viewer.activate(&choice);
            }
        });
        let weak = Rc::downgrade(self);
        let choice = item.clone();
        button.connect_button_press_event(move |button, event| {
            let Some(viewer) = weak.upgrade() else {
                return gtk::glib::Propagation::Proceed;
            };
            if event.button() == 3 {
                viewer.options(button, &choice);
                gtk::glib::Propagation::Stop
            } else if viewer.expanded.get()
                && event.button() == 1
                && event.event_type() == gtk::gdk::EventType::DoubleButtonPress
            {
                viewer.choose(&choice, false);
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
        flow.add(&button);
    }
}
