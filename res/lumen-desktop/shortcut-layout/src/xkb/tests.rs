use super::*;
pub(crate) fn keymap(layout: &str) -> String {
    let context = context().unwrap();
    let path = CString::new(env!("LUMEN_XKB_ROOT")).unwrap();
    assert_eq!(
        unsafe { xkb_context_include_path_append(context.0, path.as_ptr()) },
        1
    );
    let source = format!(
        "xkb_keymap {{ xkb_keycodes {{ include \"evdev+aliases(qwerty)\" }}; xkb_types {{ include \"complete\" }}; \
            xkb_compatibility {{ include \"complete\" }}; xkb_symbols {{ include \"pc+{layout}+inet(evdev)\" }}; }};"
    );
    let map = parse(&context, &source).unwrap();
    // SAFETY: Format 1 serializes this live map into a caller-owned allocation.
    let text = unsafe { xkb_keymap_get_as_string(map.0, 1) };
    assert!(!text.is_null());
    // SAFETY: The checked non-null serialization is terminated and copied before free.
    let value = unsafe { CStr::from_ptr(text) }
        .to_str()
        .unwrap()
        .to_string();
    // SAFETY: The map serialization uses malloc and the Rust string owns its copy.
    unsafe { libc::free(text.cast()) };
    value
}
#[test]
fn actual_us_german_layout_changes_physical_collision_without_running_commands() {
    let indexes = [0, 1, 2, 3, 4, 5, 6, 7];
    let us = Model::new(&keymap("us"), 0, &indexes).unwrap();
    let de = Model::new(&keymap("de"), 0, &indexes).unwrap();
    let plus = symbol("plus");
    let equal = symbol("equal");
    let us_plus = us.activations("symbol", plus, 4);
    let us_equal = us.activations("symbol", equal, 5);
    assert!(!us_plus.is_empty());
    assert!(!us_plus.is_disjoint(&us_equal));
    let de_plus = de.activations("symbol", plus, 4);
    let de_equal = de.activations("symbol", equal, 5);
    assert!(!de_plus.is_empty());
    assert!(de_plus.is_disjoint(&de_equal));
    assert_ne!(us.labels(&us_plus), de.labels(&de_plus));
    let code = *us_plus.iter().find(|(_, mask)| *mask == 5).unwrap();
    assert!(
        us.activations("code", code.0.into(), code.1)
            .contains(&code)
    );
}
#[test]
fn synthetic_nonidentity_indexes_preserve_pinned_compositor_consumption() {
    // This is deliberately the pinned compositor's direct mask intersection,
    // not an assumption that XKB modifier indexes universally equal WLR bits.
    let model = Model::new(&keymap("us"), 0, &[5, 1, 2, 3, 4, 0, 6, 7]).unwrap();
    // WLR Mod3 (bit5) now depresses XKB Shift (index0). Sway's direct
    // consumed-mask subtraction clears bit0, not WLR bit5.
    assert!(
        model
            .activations("symbol", symbol("plus"), 32)
            .contains(&(21, 32))
    );
    assert!(
        !model
            .activations("symbol", symbol("plus"), 0)
            .contains(&(21, 32))
    );
}
#[test]
fn malformed_or_unbounded_keymaps_refuse() {
    assert!(Model::new("", 0, &[0; 8]).is_err());
    assert!(Model::new(&"x".repeat(128 * 1024 + 1), 0, &[0; 8]).is_err());
    assert!(Model::new("", 0, &[32; 8]).is_err());
    assert!(Model::new(&keymap("us"), 8, &[0, 1, 2, 3, 4, 5, 6, 7]).is_err());
}
