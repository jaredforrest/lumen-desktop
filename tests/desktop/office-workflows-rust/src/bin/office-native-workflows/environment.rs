use super::*;
fn settings(options: &Options) -> Result<BTreeMap<String, String>> {
    fs::create_dir("/etc/nix")?;
    save(
        Path::new("/etc/nix/desktop-settings.json"),
        &json!({"applicationPreferences":serde_json::from_str::<Value>(&options.profiles_json)?}),
    )?;
    let vulkan = options
        .software_driver
        .join("share/vulkan/icd.d/lvp_icd.x86_64.json");
    let egl = options
        .software_driver
        .join("share/glvnd/egl_vendor.d/50_mesa.json");
    ensure(
        vulkan.is_file() && egl.is_file(),
        "Software driver files missing",
    )?;
    let mut values = env::vars().collect::<BTreeMap<_, _>>();
    for (key, value) in [
        ("WLR_BACKENDS", "headless".into()),
        (
            "WLR_RENDERER",
            if options.effects { "gles2" } else { "pixman" }.into(),
        ),
        ("WLR_LIBINPUT_NO_DEVICES", "1".into()),
        ("LIBGL_ALWAYS_SOFTWARE", "1".into()),
        ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe".into()),
        ("VK_DRIVER_FILES", vulkan.display().to_string()),
        ("VK_ICD_FILENAMES", vulkan.display().to_string()),
        ("__EGL_VENDOR_LIBRARY_FILENAMES", egl.display().to_string()),
        (
            "LIBGL_DRIVERS_PATH",
            options
                .software_driver
                .join("lib/dri")
                .display()
                .to_string(),
        ),
        ("WGPU_BACKEND", "vulkan".into()),
        ("SWAYSOCK", "/run/fixture/sway.sock".into()),
        ("DECKCRAFT_WAYLAND", "1".into()),
        ("DECKCRAFT_NO_AUDIO", "1".into()),
    ] {
        values.insert(key.into(), value);
    }
    if options.effects {
        values.remove("LIBGL_ALWAYS_SOFTWARE");
        for (key, value) in [
            ("WLR_RENDERER_ALLOW_SOFTWARE", "1"),
            ("WLR_RENDERER_FORCE_SOFTWARE", "1"),
        ] {
            values.insert(key.into(), value.into());
        }
    }
    Ok(values)
}
fn provenance(options: &Options) -> Result<Value> {
    let mut facts = json!({});
    facts["testSources"] = json!(lumen_office_workflows::fixture_sources()?);
    let mut installed = BTreeMap::new();
    for binary in [
        &options.writer,
        &options.sheet,
        &options.slides,
        &options.sway,
        &options.pointer_tool,
        &options.keyboard_tool,
    ] {
        installed.insert(binary.display().to_string(), sha(binary)?);
    }
    facts["installedBinaries"] = json!(installed);
    Ok(facts)
}
impl Native {
    pub(super) fn new(options: Options) -> Result<Self> {
        let uid = lumen_office_workflows::real_uid();
        let hostname = fs::read_to_string("/proc/sys/kernel/hostname")?
            .trim()
            .to_owned();
        ensure(
            std::process::id() == 1
                && uid != 0
                && hostname == "fixture"
                && env::var("HOME")? == "/home/fixture",
            "Private application boundary required",
        )?;
        ensure(
            !["dri", "snd", "video0"]
                .iter()
                .any(|name| Path::new("/dev").join(name).exists())
                && Path::new("/dev/udmabuf").exists() == options.effects,
            "Unexpected hardware paths",
        )?;
        let out = &options.output;
        let mut facts = provenance(&options)?;
        let mut values = settings(&options)?;
        let gid = lumen_office_workflows::real_gid();
        facts["boundary"] = json!({"uid":uid,"gid":gid,"pid":std::process::id(),"hostname":hostname,
                "home":env::var("HOME")?,"hardwarePathsAbsent":true,"softwareAllocatorExposed":options.effects,
                "renderer":values["WLR_RENDERER"]});
        let name = options.name();
        let port = 34217u16;
        values.insert(
            format!("{}_CONTROL_PORT", name.to_uppercase()),
            port.to_string(),
        );
        let source = out.join(format!("{}-working.{}", options.app, options.extension()));
        Ok(Self {
            options,
            env: values,
            processes: Vec::new(),
            keyboard: None,
            control: None,
            pointer: None,
            facts,
            checks: Vec::new(),
            source,
            window: Value::Null,
            pid: 0,
            port,
            chooser: None,
            a11y: None,
        })
    }
}
