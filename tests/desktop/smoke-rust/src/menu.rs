use super::*;
impl Driver {
    pub(super) fn menu_only(&self) -> Result<()> {
        let mut layouts = Vec::new();
        for width in [1080, 720, 480] {
            self.run_command(
                "swaymsg",
                &[&format!("output HEADLESS-1 resolution {width}x1000")],
            )?;
            self.wait_for("menu width", || {
                Ok(self.ipc_json("menuLayoutStatus", &[])?[0]["width"] == width)
            })?;
            let layout = self.ipc_json("menuLayoutStatus", &[])?[0].clone();
            require(
                number(&layout, "menuEnd")? <= number(&layout, "statusStart")? - 4.,
                format!("Menu and status collided: {layout}"),
            )?;
            if width == 480 {
                require(
                    integer(&layout, "overflow")? > 0,
                    format!("Expected 480px overflow: {layout}"),
                )?;
            }
            self.menu_overflow(&layout, width)?;
            layouts.push(layout);
        }
        self.check_shell_log(&[
            "Failed to load configuration",
            "ReferenceError:",
            "TypeError:",
            "polish() loop",
            "Binding loop detected",
            "Unable to assign",
        ])?;
        let result = json!({"passed":true,"checks":["1080/720/480 no menu-status collision",
                    "hidden menus and status actions in overflow","real keyboard selection, activation and dismissal"],
                "layouts":layouts});
        save_json(&self.run.join("result.json"), &result)?;
        println!("{}", self.run.join("result.json").display());
        Ok(())
    }
    pub(super) fn check_shell_log(&self, markers: &[&str]) -> Result<()> {
        let log = fs::read_to_string(self.run.join("shell.log"))?;
        for marker in markers {
            require(
                !log.contains(marker),
                format!("Shell log contains {marker}: {log}"),
            )?;
        }
        Ok(())
    }
    pub(super) fn widgets(&self) -> Result<()> {
        self.wait_for("desktop widget", || {
            Ok(self.ipc_json("desktopWidgetStatus", &[])?["outputs"]
                .as_array()
                .is_some_and(|items| !items.is_empty()))
        })?;
        let state = self.ipc_json("desktopWidgetStatus", &[])?;
        require(
            state["error"].as_str().unwrap_or("").is_empty(),
            format!("Widget error: {state}"),
        )?;
        let valid = state["outputs"].as_array().is_some_and(|items| {
            items.iter().any(|widget| {
                widget["visible"] == true
                    && widget["widgetWidth"].as_f64().unwrap_or(0.) > 100.
                    && widget["widgetHeight"].as_f64().unwrap_or(0.) > 100.
                    && widget["monochrome"] == true
            })
        });
        require(valid, format!("Desktop widget failed: {state}"))?;
        save_json(&self.run.join("desktop-widgets.json"), &state)?;
        thread::sleep(Duration::from_millis(500));
        self.capture("desktop-widgets.png")?;
        Ok(())
    }

    fn menu_overflow(&self, layout: &Value, width: i32) -> Result<()> {
        if integer(&layout, "overflow")? > 0 {
            self.ipc("menu", &["Overflow"])?;
            self.wait_for("overflow menu", || {
                Ok(self.ipc_json("layout", &[])?[0]["menu"] == "Overflow")
            })?;
            self.key(&["-k", "Down"])?;
            self.wait_for("overflow selection", || {
                Ok(self.ipc_json("layout", &[])?[0]["selectedIndex"]
                    .as_i64()
                    .unwrap_or(-1)
                    >= 0)
            })?;
            thread::sleep(Duration::from_millis(300));
            self.capture(&format!("menu-overflow-{width}.png"))?;
            self.key(&["-k", "Return"])?;
            self.wait_for("overflow activation", || {
                Ok(self.ipc_json("layout", &[])?[0]["menu"] != "Overflow")
            })?;
            self.key(&["-k", "Escape"])?;
        }
        Ok(())
    }
}
