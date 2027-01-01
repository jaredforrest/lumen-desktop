use std::collections::BTreeMap;

pub(crate) fn render(vars: &mut BTreeMap<String, String>, effects: bool) {
    for (key, value) in [
        ("WLR_BACKENDS", "headless"),
        ("WLR_RENDERER", if effects { "gles2" } else { "pixman" }),
        (
            "WLR_RENDERER_FORCE_SOFTWARE",
            if effects { "1" } else { "0" },
        ),
        ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
        ("LIBGL_ALWAYS_SOFTWARE", "1"),
        ("WLR_LIBINPUT_NO_DEVICES", "1"),
    ] {
        vars.insert(key.into(), value.into());
    }
}

#[test]
fn isolate_inputs_and_preserve_the_output_count() {
    for (effects, renderer, software) in [(false, "pixman", "0"), (true, "gles2", "1")] {
        let mut vars = BTreeMap::from([("WLR_HEADLESS_OUTPUTS".into(), "2".into())]);
        render(&mut vars, effects);
        assert_eq!(vars["WLR_HEADLESS_OUTPUTS"], "2");
        assert_eq!(vars["WLR_RENDERER"], renderer);
        assert_eq!(vars["WLR_RENDERER_FORCE_SOFTWARE"], software);
        assert_eq!(vars["WLR_LIBINPUT_NO_DEVICES"], "1");
        assert_eq!(vars["WLR_BACKENDS"], "headless");
        assert_eq!(vars["LIBGL_ALWAYS_SOFTWARE"], "1");
        assert_eq!(vars["WLR_RENDERER_ALLOW_SOFTWARE"], "1");
    }
}
