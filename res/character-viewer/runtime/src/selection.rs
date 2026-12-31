use super::{
    AtkObjectExt, ButtonExt, ContainerExt, Duration, EntryExt, GtkWindowExt, LabelExt, PopoverExt,
    Rc, StyleContextExt, Value, Viewer, WidgetExt, base_key, json, render_sections, save_state,
    target,
};
impl Viewer {
    pub(super) fn activate(self: &Rc<Self>, item: &Value) {
        if self
            .popover
            .borrow()
            .as_ref()
            .is_some_and(|popover| popover.is_visible())
        {
            return;
        }
        for (button, choice) in self.buttons.borrow().iter() {
            if self.expanded.get() && choice["text"] == item["text"] {
                button.style_context().add_class("selected");
            } else {
                button.style_context().remove_class("selected");
            }
        }
        self.update_details(item);
        for child in self.tones.children() {
            self.tones.remove(&child);
        }
        if let Some(variants) =
            self.data["variants"][base_key(item["text"].as_str().unwrap_or(""))].as_array()
        {
            if variants.len() > 1 {
                for variant in variants {
                    self.add_tone(variant);
                }
            }
        }
        self.tones.show_all();
        if !self.expanded.get() {
            self.choose(item, false);
        }
    }

    fn update_details(&self, item: &Value) {
        *self.selected.borrow_mut() = Some(item.clone());
        if item["symbol"] == true {
            self.preview.style_context().add_class("text-preview");
        } else {
            self.preview.style_context().remove_class("text-preview");
        }
        self.preview.set_text(item["text"].as_str().unwrap_or(""));
        self.name.set_text(item["name"].as_str().unwrap_or(""));
        self.code.set_text(
            &item["text"]
                .as_str()
                .unwrap_or("")
                .chars()
                .map(|ch| format!("U+{:04X}", ch as u32))
                .collect::<Vec<_>>()
                .join(" "),
        );
        for button in [
            &self.insert_button,
            &self.copy_button,
            &self.favorite_button,
        ] {
            button.set_sensitive(true);
        }
        let saved = self.state.borrow()["favorites"]
            .as_array()
            .is_some_and(|items| items.contains(&item["text"]));
        self.favorite_button.set_label(if saved {
            "Remove from Favourites"
        } else {
            "Add to Favourites"
        });
    }
    pub(super) fn add_tone(self: &Rc<Self>, variant: &Value) {
        let button = gtk::Button::with_label(variant["text"].as_str().unwrap_or(""));
        button.set_tooltip_text(variant["name"].as_str());
        if let (Some(accessible), Some(name)) = (button.accessible(), variant["name"].as_str()) {
            accessible.set_name(name);
        }
        let weak = Rc::downgrade(self);
        let variant = variant.clone();
        button.connect_clicked(move |_| {
            if let Some(viewer) = weak.upgrade() {
                viewer.choose_tone(&variant);
            }
        });
        self.tones.add(&button);
    }
    pub(super) fn choose_tone(&self, item: &Value) {
        let Some(text) = item["text"].as_str() else {
            return;
        };
        self.state.borrow_mut()["tones"][base_key(text)] = json!(text);
        let _ = save_state(&self.state_path, &self.state.borrow());
        self.choose(item, false);
    }

    pub(super) fn choose_first(&self) {
        let groups = render_sections(
            &self.data,
            &self.state.borrow(),
            &self.section.borrow(),
            &self.search.text(),
            self.expanded.get(),
        );
        if let Some(item) = groups
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|group| group["items"].as_array().and_then(|items| items.first()))
        {
            self.choose(item, false);
        }
    }

    pub(super) fn toggle_favorite(self: &Rc<Self>, item: &Value) {
        let Some(text) = item["text"].as_str() else {
            return;
        };
        let mut state = self.state.borrow_mut();
        let mut favorites = state["favorites"].as_array().cloned().unwrap_or_default();
        if let Some(index) = favorites
            .iter()
            .position(|value| value.as_str() == Some(text))
        {
            favorites.remove(index);
        } else {
            favorites.push(json!(text));
        }
        state["favorites"] = Value::Array(favorites);
        let _ = save_state(&self.state_path, &state);
        drop(state);
        if let Some(popover) = self.popover.borrow().as_ref() {
            popover.popdown();
        }
        self.activate(item);
        self.render();
    }

    pub(super) fn choose(&self, item: &Value, copy_only: bool) {
        let Some(text) = item["text"].as_str() else {
            return;
        };
        if self.choosing.replace(true) {
            return;
        }
        let mut state = self.state.borrow_mut();
        let mut recent = vec![json!(text)];
        recent.extend(
            state["recent"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|value| value.as_str() != Some(text))
                .take(39)
                .cloned(),
        );
        state["recent"] = Value::Array(recent);
        let _ = save_state(&self.state_path, &state);
        if self.native {
            let text = text.to_owned();
            let window = self.window.clone();
            let bridge = self
                .bridge
                .clone()
                .expect("native viewer has an input bridge");
            let generation = self.generation;
            gtk::glib::timeout_add_local_once(Duration::from_millis(80), move || {
                if copy_only {
                    target::insert_or_copy(&text, None, true);
                } else if !bridge.commit(&text, generation) {
                    target::insert_or_copy(&text, None, true);
                    eprintln!("Original text field is no longer active; character copied");
                }
                gtk::glib::timeout_add_local_once(Duration::from_millis(80), move || {
                    bridge.hide();
                    window.close();
                });
            });
            return;
        }
        self.window.hide();
        let text = text.to_owned();
        let target = self.target.clone();
        let window = self.window.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(180), move || {
            target::insert_or_copy(&text, target.as_ref(), copy_only);
            window.close();
        });
    }
}
