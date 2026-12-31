use super::launch::{run_open, uri};
use super::{
    Captured, Facts, HashMap, Path, PathBuf, Selection, Unavailable, Value, fs, random_token,
};
use gio::prelude::{AppInfoExt, Cast};
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct AppFacts {
    registration: Facts,
    resolved: PathBuf,
    target: Facts,
}

#[derive(Clone, Debug)]
pub(super) struct AppChoice {
    filename: PathBuf,
    facts: AppFacts,
}

pub(super) fn application_facts(path: &Path) -> Result<AppFacts, Unavailable> {
    let missing = || {
        Unavailable::new(
            "application_unavailable",
            "This application registration is unavailable",
        )
    };
    let resolved = fs::canonicalize(path).map_err(|_| missing())?;
    let registration = Facts::read(path).map_err(|_| missing())?;
    let target = Facts::read(&resolved).map_err(|_| missing())?;
    if target.0[2] as u32 & 0o170000 != 0o100000 {
        return Err(missing());
    }
    Ok(AppFacts {
        registration,
        resolved,
        target,
    })
}

fn content_type(path: &Path) -> &str {
    mime_guess::from_path(path)
        .first_raw()
        .unwrap_or("application/octet-stream")
}

fn stale_choice() -> Unavailable {
    Unavailable::new(
        "application_unavailable",
        "This application chooser is no longer current",
    )
}
impl Selection {
    fn application(&self, id: &str, choice: Option<&str>) -> Result<&AppChoice, Unavailable> {
        let (generation, choices) = self.choices.as_ref().ok_or_else(stale_choice)?;
        if Some(generation.as_str()) != choice {
            return Err(stale_choice());
        }
        choices.get(id).ok_or_else(stale_choice)
    }
}
impl AppChoice {
    fn check(&self) -> Result<(), Unavailable> {
        if application_facts(&self.filename).ok().as_ref() != Some(&self.facts) {
            return Err(Unavailable::new(
                "application_unavailable",
                "The selected application changed",
            ));
        }
        Ok(())
    }
}
impl AppChoice {
    fn resolve(&self, mime: &str, app_id: &str) -> Result<gio::AppInfo, Unavailable> {
        gio::AppInfo::all_for_type(mime)
            .into_iter()
            .find(|app| {
                app.should_show()
                    && app.id().as_deref() == Some(app_id)
                    && app
                        .downcast_ref::<gio::DesktopAppInfo>()
                        .and_then(|desktop| desktop.filename())
                        .as_deref()
                        == Some(self.filename.as_path())
            })
            .ok_or_else(|| {
                Unavailable::new(
                    "application_unavailable",
                    "This application is no longer available",
                )
            })
    }
}
impl Captured {
    pub fn applications(&self, key: &str) -> Result<Value, Unavailable> {
        let selected = self.selected(key)?;
        let mime = content_type(&selected.path);
        let default = gio::AppInfo::default_for_type(mime, false).and_then(|app| app.id());
        let mut choices = HashMap::new();
        let mut rows = Vec::new();
        for app in gio::AppInfo::all_for_type(mime) {
            if !app.should_show() {
                continue;
            }
            let Some(id) = app.id() else {
                continue;
            };
            let Some(filename) = app
                .downcast_ref::<gio::DesktopAppInfo>()
                .and_then(|desktop| desktop.filename())
            else {
                continue;
            };
            let Ok(facts) = application_facts(&filename) else {
                continue;
            };
            rows.push(
                serde_json::json!({"id":id.to_string(),"name":app.display_name().to_string(),
                        "default":default.as_deref()==Some(id.as_str())}),
            );
            choices.insert(id.to_string(), AppChoice { filename, facts });
        }
        self.selected(key)?;
        let generation = random_token()?;
        let mut entries = self.entries.lock().unwrap();
        let entry = entries.get_mut(key).ok_or_else(|| {
            Unavailable::new(
                "source_changed",
                "This captured selection is no longer available",
            )
        })?;
        entry.choices = Some((generation.clone(), choices));
        Ok(serde_json::json!({"applications":rows,"choice":generation}))
    }

    pub fn dispatch(
        &self,
        key: &str,
        action: &str,
        application: Option<&str>,
        choice: Option<&str>,
    ) -> Result<Value, Unavailable> {
        let selected = self.selected(key)?;
        if action == "open" {
            self.selected(key)?;
            run_open("xdg-open", &[&uri(&selected.path)])?;
            return Ok(serde_json::json!({"ok":true,"dispatched":true}));
        }
        if action != "open-with" && action != "set-default" {
            return Err(Unavailable::new(
                "invalid_request",
                "Unsupported captured action",
            ));
        }
        self.dispatch_application(key, &selected, action, application, choice)
    }
    fn dispatch_application(
        &self,
        key: &str,
        selected: &Selection,
        action: &str,
        application: Option<&str>,
        choice: Option<&str>,
    ) -> Result<Value, Unavailable> {
        let app_id = application.ok_or_else(stale_choice)?;
        let selected_app = selected.application(app_id, choice)?;
        selected_app.check()?;
        let mime = content_type(&selected.path);
        let app = selected_app.resolve(mime, app_id)?;
        self.selected(key)?;
        selected_app.check()?;
        if action == "set-default" {
            app.set_as_default_for_type(mime).map_err(|_| {
                Unavailable::new(
                    "provider_failure",
                    "The default application could not be changed",
                )
            })?;
            return Ok(serde_json::json!({"ok":true}));
        }
        self.selected(key)?;
        selected_app.check()?;
        let filename = selected_app.filename.to_str().ok_or_else(|| {
            Unavailable::new(
                "application_unavailable",
                "This application cannot open files",
            )
        })?;
        run_open("gio", &["launch", filename, &uri(&selected.path)])?;
        Ok(serde_json::json!({"ok":true,"dispatched":true}))
    }
}
