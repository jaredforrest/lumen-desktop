use super::*;

impl Clock {
    pub(super) fn start_service(&mut self) -> Result<()> {
        let helper = self
            .f
            .env
            .get("LUMEN_NOTIFICATION_HELPER")
            .ok_or("notification helper missing")?
            .clone();
        self.f
            .launch(&helper, &["serve"], "notifications.log", false)?;
        wait("private notification service", 15, || {
            Ok(owner(&self.bus, "org.freedesktop.Notifications")?.then_some(()))
        })?;
        Ok(())
    }
}

impl Clock {
    pub(super) fn send_notification(&mut self) -> Result<u32> {
        let api = Proxy::new(
            &self.bus,
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
        )?;
        let hints: HashMap<&str, zbus::zvariant::Value<'_>> = HashMap::new();
        let notice: u32 = api.call(
            "Notify",
            &(
                "Clock fixture",
                0u32,
                "",
                "Synthetic retained notification",
                "Synthetic private body",
                Vec::<&str>::new(),
                hints,
                0i32,
            ),
        )?;
        wait("real retained notification", 15, || {
            Ok(self.state()?["history"]
                .as_array()
                .and_then(|rows| {
                    rows.iter().find(|r| {
                        r["id"] == notice && r["summary"] == "Synthetic retained notification"
                    })
                })
                .cloned())
        })?;
        self.checks.push(
            "Production notification transport retains exact synthetic content on private bus",
        );
        Ok(notice)
    }
}

impl Clock {
    pub(super) fn verify_notification(&mut self, notice: u32) -> Result<()> {
        ensure(
            self.state()?["history"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|r| r["id"] == notice && r["summary"] == "Synthetic retained notification")
            }),
            "Retained notification changed",
        )?;
        self.checks
            .push("Toggle and dismissal preserve retained notification identity and content");
        Ok(())
    }
}

impl Clock {
    pub(super) fn check_effects(&mut self) -> Result<()> {
        if self.o.effects {
            let log = fs::read_to_string(self.f.out.join("sway.log"))?;
            for marker in [
                "Creating scenefx FX renderer",
                "Using OpenGL ES",
                "GL renderer: llvmpipe",
                "FX RENDERER: Shaders Initialized Successfully",
                "Trying udmabuf allocator",
                "Created GL FBO for buffer",
            ] {
                ensure(
                    log.contains(marker),
                    format!("Missing effects marker: {marker}"),
                )?
            }
        }
        Ok(())
    }
}

impl Clock {
    pub(super) fn report(&mut self) -> Result<()> {
        let packages = json!({"launcher":{"path":s(&self.o.launcher),"sha256":sha_file(&self.o.launcher)?},
                "compositor":{"path":s(&self.o.sway),"sha256":sha_file(&self.o.sway)?},
                "pointer":{"path":s(&self.o.pointer),"sha256":sha_file(&self.o.pointer)?}});
        fs::write(
            self.f.out.join("result.json"),
            serde_json::to_vec_pretty(
                &json!({"passed":true,"checks":self.checks,"effects":self.o.effects,
                    "sourceRevision":self.o.revision,"fixtureSha256":sha_file(&env::current_exe()?)?,
                    "packages":packages,"scope":"Actual full shell clock and physical pointer/keyboard; \
                    synthetic private notifications/calendar, no account or reference measurement claim"}),
            )?,
        )?;
        println!("PASS actual installed clock {} checks", self.checks.len());
        Ok(())
    }
}
