use super::{
    Activation, BTreeSet, CStr, Map, Model, State, context, parse, ptr, symbol_name, syms,
    xkb_keymap_key_get_name, xkb_keymap_key_get_syms_by_level, xkb_keymap_max_keycode,
    xkb_keymap_min_keycode, xkb_keymap_num_layouts, xkb_state_key_get_consumed_mods2,
    xkb_state_key_get_layout, xkb_state_key_get_syms, xkb_state_new, xkb_state_update_mask,
};
impl Model {
    pub fn new(text: &str, layout: u32, indexes: &[u32]) -> Result<Self, String> {
        if indexes.len() != 8 || indexes.iter().any(|i| *i != u32::MAX && *i >= 32) {
            return Err("Invalid keyboard modifier indexes".into());
        }
        let context = context()?;
        let map = parse(&context, text)?;
        let min = unsafe { xkb_keymap_min_keycode(map.0) };
        let max = unsafe { xkb_keymap_max_keycode(map.0) };
        let layouts = unsafe { xkb_keymap_num_layouts(map.0) };
        if max > 1023 || min > max || layouts > 8 || layout >= layouts {
            return Err("Keyboard layout exceeds observation limits".into());
        }
        let state = State(unsafe { xkb_state_new(map.0) });
        if state.0.is_null() {
            return Err("Keyboard state unavailable".into());
        }
        let mut result = Self::default();
        for code in min..=max {
            let name = unsafe { xkb_keymap_key_get_name(map.0, code) };
            if name.is_null() {
                continue;
            }
            let name = unsafe { CStr::from_ptr(name) }
                .to_str()
                .map_err(|_| "Invalid keyboard key name")?;
            if name.len() > 64 {
                return Err("Keyboard key name exceeds limits".into());
            }
            unsafe { xkb_state_update_mask(state.0, 0, 0, 0, 0, 0, layout) };
            let group = unsafe { xkb_state_key_get_layout(state.0, code) };
            let mut base = ptr::null();
            let count =
                unsafe { xkb_keymap_key_get_syms_by_level(map.0, code, group, 0, &mut base) };
            let label = syms(base, count)
                .first()
                .map(|symbol| symbol_name(*symbol))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| name.to_string());
            result.names.insert(code as u16, label);
            result.add_activations(&state, &map, layout, indexes, code);
        }
        Ok(result)
    }

    fn add_activations(
        &mut self,
        state: &State,
        map: &Map,
        layout: u32,
        indexes: &[u32],
        code: u32,
    ) {
        for mask in 0..=255u8 {
            let mut xkb_mask = 0;
            for (bit, index) in indexes.iter().enumerate() {
                if mask & (1 << bit) != 0 && *index != u32::MAX {
                    xkb_mask |= 1u32 << index
                }
            }
            unsafe { xkb_state_update_mask(state.0, xkb_mask, 0, 0, 0, 0, layout) };
            let group = unsafe { xkb_state_key_get_layout(state.0, code) };
            let mut pointer = ptr::null();
            let count =
                unsafe { xkb_keymap_key_get_syms_by_level(map.0, code, group, 0, &mut pointer) };
            for sym in syms(pointer, count) {
                self.symbols
                    .entry((sym, mask))
                    .or_default()
                    .insert((code as u16, mask));
            }
            let count = unsafe { xkb_state_key_get_syms(state.0, code, &mut pointer) };
            // Deliberately mirrors the pinned Sway consumed-mask operation.
            let consumed = unsafe { xkb_state_key_get_consumed_mods2(state.0, code, 0) };
            let translated = mask & !(consumed as u8);
            for sym in syms(pointer, count) {
                self.symbols
                    .entry((sym, translated))
                    .or_default()
                    .insert((code as u16, mask));
            }
            self.codes
                .entry((code, mask))
                .or_default()
                .insert((code as u16, mask));
        }
    }
    pub fn activations(&self, kind: &str, key: u32, mask: u8) -> BTreeSet<Activation> {
        if kind == "code" {
            self.codes.get(&(key, mask))
        } else {
            self.symbols.get(&(key, mask))
        }
        .cloned()
        .unwrap_or_default()
    }
    pub fn labels(&self, activations: &BTreeSet<Activation>) -> Vec<String> {
        // Lock and Num Lock variants do not require duplicate keycap previews.
        let mut values = activations
            .iter()
            .filter(|(_, mask)| mask & 18 == 0)
            .map(|(code, mask)| {
                let mut parts = Vec::new();
                for (bit, name) in [
                    (0, "Shift"),
                    (2, "Ctrl"),
                    (3, "Alt"),
                    (5, "Mod3"),
                    (6, "Super"),
                    (7, "AltGr"),
                ] {
                    if mask & (1 << bit) != 0 {
                        parts.push(name.to_string());
                    }
                }
                parts.push(
                    self.names
                        .get(code)
                        .cloned()
                        .unwrap_or_else(|| format!("Code {code}")),
                );
                parts.join("+")
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        values.truncate(8);
        values
    }
}
