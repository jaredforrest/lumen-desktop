use super::*;
impl Native {
    pub(in super::super) fn copy_same(&mut self, expected: &Value, original: &str) -> Result<()> {
        ensure(
            self.picker_capture()? == *expected && sha(&self.source)? == original,
            "Copy export changed active content, saved path, dirty state or source",
        )
    }
    pub(in super::super) fn copy_button(&self, name: &str) -> Result<Value> {
        wait(&format!("actual owned {name} control"), || {
            self.a11y
                .as_ref()
                .ok_or("AT-SPI unavailable")?
                .find(self.pid as u32, name, true)
        })
    }
    pub(in super::super) fn copy_click(
        &mut self,
        name: &str,
        events: &[&str],
    ) -> Result<(f64, f64)> {
        let row = self.copy_button(name)?;
        ensure(
            ["button", "push button", "role:43"].contains(&row["role"].as_str().unwrap_or(""))
                && row["sensitive"] == true,
            "Captured export action is not a sensitive button",
        )?;
        let bounds = self
            .a11y
            .as_ref()
            .ok_or("AT-SPI unavailable")?
            .bounds_captured(&row)?;
        let origin_x =
            number(&self.window["rect"]["x"])? + number(&self.window["window_rect"]["x"])?;
        let origin_y =
            number(&self.window["rect"]["y"])? + number(&self.window["window_rect"]["y"])?;
        let point = (
            origin_x + bounds.0 as f64 + bounds.2 as f64 / 2.,
            origin_y + bounds.1 as f64 + bounds.3 as f64 / 2.,
        );
        self.set_fact(
            "copyExportCapturedControl",
            json!({"button":row,"bounds":bounds,"origin":[origin_x,origin_y]}),
        );
        self.pointer_events(point.0, point.1, events)?;
        Ok(point)
    }
    pub(in super::super) fn copy_open_export(&mut self, format: &str) -> Result<()> {
        self.control
            .as_mut()
            .ok_or("Control unavailable")?
            .command(
                "writer",
                "ui.backstage",
                Some(json!({"value":true,"page":"export"})),
            )?;
        self.copy_click(
            if format == "docx" {
                "Word document (*.docx)"
            } else {
                "OpenDocument Text (*.odt)"
            },
            &["p", "r"],
        )?;
        Ok(())
    }
    pub(in super::super) fn copy_warning(&mut self) -> Result<Value> {
        let state = wait("conversion warning before destination chooser", || {
            let value = self.app_ui()?;
            Ok((!value["dialog"].is_null() || value["fileDialogOpen"] == true).then_some(value))
        })?;
        ensure(
            state["fileDialogOpen"] != true && self.owned_choosers()?.is_empty(),
            "Lossy conversion opened destination without consent",
        )?;
        ensure(
            state["dialog"]["dialog"] == "formatLoss" && state["dialog"]["loses_password"] == true,
            "Protected conversion warning missing",
        )?;
        let notice = self.a11y.as_ref().ok_or("AT-SPI unavailable")?.find(
            self.pid as u32,
            "converted file will be unencrypted",
            false,
        )?;
        ensure(
            notice.is_some(),
            "Unencrypted conversion warning is not accessible",
        )?;
        Ok(state)
    }
}
