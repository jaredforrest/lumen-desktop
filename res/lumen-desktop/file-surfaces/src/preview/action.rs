use super::content::run_content;
use super::{
    AtomicBool, Facts, Path, PreviewSession, Unavailable, Value, fs, json, markup,
    unavailable,
};
use crate::captured::Selection;
impl PreviewSession {
    pub fn resource_action(
        &self,
        capability: &str,
        operation: &str,
        application: Option<&str>,
        choice: Option<&str>,
        parameters: &Value,
        cancel: &AtomicBool,
    ) -> Result<Value, Unavailable> {
        let selected = self.actions.selected(capability)?;
        let lease = self.resources.begin()?;
        let result = (|| {
            if let Some(token) = selected.resource_token.as_deref() {
                self.resources.retain(&lease, token)?;
            }
            let _pin = self.resources.pin(&lease)?;
            let mut result = match operation {
                "applications" => self.actions.applications(capability)?,
                "open" | "open-with" | "set-default" => {
                    self.actions
                        .dispatch(capability, operation, application, choice)?
                }
                "ocr" | "cutout" => {
                    self.content_action(&selected, capability, operation, parameters, cancel)?
                }
                "image-markup-info" | "image-markup" => {
                    self.annotate(&selected, capability, operation, parameters, cancel)?
                }
                _ => return Err(unavailable("invalid_request", "Unsupported preview action")),
            };
            if !result.is_object() {
                result = json!({"reason":"provider_failure","error":"The provider returned an invalid result"});
            }
            Ok(result)
        })();
        self.resources.release(&lease);
        result
    }
    fn content_action(
        &self,
        selected: &Selection,
        capability: &str,
        operation: &str,
        parameters: &Value,
        cancel: &AtomicBool,
    ) -> Result<Value, Unavailable> {
        let resource = selected.resource.as_deref().ok_or_else(|| {
            unavailable(
                "unsupported",
                "This preview does not support that content action",
            )
        })?;
        if !fs::symlink_metadata(resource).is_ok_and(|info| info.is_file()) {
            return Err(unavailable(
                "source_changed",
                "The retained preview is unavailable",
            ));
        }
        let mut result = run_content(resource, operation, parameters, cancel)?;
        self.actions.selected(capability)?;
        if result.get("error").is_some() && result.get("reason").is_none() {
            result["reason"] = json!("provider_failure");
        }
        if operation == "cutout" {
            if let Some(subject) = result["subject"].as_str() {
                result["subjectFacts"] = json!(Facts::read(Path::new(subject))?.wire());
            }
        }
        Ok(result)
    }
    fn annotate(
        &self,
        selected: &Selection,
        capability: &str,
        operation: &str,
        parameters: &Value,
        cancel: &AtomicBool,
    ) -> Result<Value, Unavailable> {
        let resource = selected
            .resource
            .as_deref()
            .ok_or_else(|| unavailable("unsupported", "This preview cannot be annotated"))?;
        let validate = || self.actions.selected(capability).map(|_| ());
        validate()?;
        let result = if operation == "image-markup-info" {
            let value = markup::describe(resource)?;
            validate()?;
            value
        } else {
            markup::save(resource, &selected.path, parameters, cancel, &validate)?
        };
        Ok(result)
    }
}
