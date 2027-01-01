use super::*;

impl Native {
    pub(super) fn setup_environment(&mut self) -> Result<()> {
        if let Some(directory) = &self.opt.gtk_theme_directory {
            let name = directory
                .file_name()
                .and_then(|v| v.to_str())
                .ok_or("GTK theme name")?;
            let themes =
                Path::new(self.env.get("XDG_DATA_HOME").ok_or("data home")?).join("themes");
            fs::create_dir_all(&themes)?;
            std::os::unix::fs::symlink(directory, themes.join(name))?;
            let settings =
                Path::new(self.env.get("XDG_CONFIG_HOME").ok_or("config home")?).join("gtk-3.0");
            fs::create_dir_all(&settings)?;
            fs::write(
                settings.join("settings.ini"),
                format!(
                    "[Settings]\ngtk-theme-name={name}\ngtk-font-name=Interlude Variable \
                        10\ngtk-decoration-layout=close,minimize,maximize:\n"
                ),
            )?;
            self.env.insert("GTK_THEME".into(), name.into());
        }
        let fontconfig = self.runtime.join("fonts.conf");
        fs::write(
            &fontconfig,
            format!(
                "<?xml version=\"1.0\"?><!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\
            <fontconfig><dir>{}</dir><cachedir>{}/fontconfig</cachedir></fontconfig>",
                self.opt.font_directory.display(),
                self.env.get("XDG_CACHE_HOME").ok_or("cache home")?
            ),
        )?;
        self.env
            .insert("FONTCONFIG_FILE".into(), fontconfig.display().to_string());
        let egl = self
            .opt
            .software_driver
            .join("share/glvnd/egl_vendor.d/50_mesa.json");
        ensure(egl.is_file(), "Software EGL vendor missing")?;
        for (key, value) in [
            ("__EGL_VENDOR_LIBRARY_FILENAMES", egl.display().to_string()),
            (
                "LIBGL_DRIVERS_PATH",
                self.opt
                    .software_driver
                    .join("lib/dri")
                    .display()
                    .to_string(),
            ),
            ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe".into()),
        ] {
            self.env.insert(key.into(), value);
        }
        Ok(())
    }
    pub(super) fn start(&mut self) -> Result<()> {
        self.start_bus()?;
        self.setup_environment()?;
        if matches!(
            self.opt.workflow,
            Workflow::Permissions | Workflow::Library | Workflow::KeyboardSave
        ) {
            let prefix = self.opt.at_spi_prefix.clone();
            let mut updated = self.env.clone();
            self.a11y = Some(accessibility_dbus::start(&prefix, &mut updated, self)?);
            self.env = updated;
        }
        self.start_sway()?;
        self.start_browser()
    }
}
