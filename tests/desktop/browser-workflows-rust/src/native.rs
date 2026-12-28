//! Actual retained-browser workflow inside the private application boundary.
use crate::accessibility_dbus::{self, AccessibilityHost, BusProvider};
use crate::boundary::{Options, Workflow};
use crate::capabilities::Inventory;
use crate::keyboard::PhysicalKeyboard;
use crate::paint::{Image, match_paint};
use crate::portal::{self, PortalHost};
use crate::protocol::PipeTransport;
use crate::server::FixtureServer;
use crate::{Result, fail};
use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

mod capture;
mod chooser;
mod common;
mod compositor;
mod download_controls;
mod downloads;
mod environment;
mod keyboard_save;
mod new_save;
mod outcomes;
mod pointer;
mod process;
mod providers;
mod session;
mod startup;
mod tabs;

fn ensure(value: bool, message: impl Into<String>) -> Result<()> {
    if value { Ok(()) } else { Err(fail(message)) }
}
fn save(path: &Path, value: &Value) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}
fn text(path: &Path) -> Result<String> {
    Ok(fs::read_to_string(path)?)
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn as_f64(value: &Value, key: &str) -> Result<f64> {
    value[key]
        .as_f64()
        .ok_or_else(|| fail(format!("missing {key}")))
}
fn as_i64(value: &Value, key: &str) -> Result<i64> {
    value[key]
        .as_i64()
        .ok_or_else(|| fail(format!("missing {key}")))
}
fn wait<T>(
    label: &str,
    timeout: Duration,
    mut probe: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let end = Instant::now() + timeout;
    loop {
        if let Ok(Some(value)) = probe() {
            return Ok(value);
        }
        if Instant::now() >= end {
            return Err(fail(format!("Browser acceptance deadline: {label}")));
        }
        thread::sleep(Duration::from_millis(50));
    }
}
struct Managed(Child);
impl Managed {
    fn stop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            unsafe {
                libc::killpg(self.0.id() as i32, libc::SIGTERM);
            }
        }
        let end = Instant::now() + Duration::from_secs(5);
        while self.0.try_wait().ok().flatten().is_none() {
            if Instant::now() >= end {
                unsafe {
                    libc::killpg(self.0.id() as i32, libc::SIGKILL);
                }
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.0.wait();
    }
}
pub struct Native {
    pub opt: Options,
    pub env: BTreeMap<String, String>,
    pub out: PathBuf,
    pub runtime: PathBuf,
    processes: Vec<Managed>,
    pub server: Option<FixtureServer>,
    pub browser: Option<PipeTransport>,
    pub keyboard: Option<PhysicalKeyboard>,
    pointer: Option<Managed>,
    pub a11y: Option<BusProvider>,
    pub profile: PathBuf,
    pub downloads: PathBuf,
    pub version: Value,
    pub inventory: Inventory,
    pub target: Value,
    pub session: String,
    pub main: Value,
    pub checks: Vec<String>,
    pub command: Vec<String>,
    chooser_mapped: BTreeMap<i64, Instant>,
    portal_facts: Option<Value>,
    keyboard_route_active: bool,
}
impl Drop for Native {
    fn drop(&mut self) {
        if let Some(keyboard) = self.keyboard.as_mut() {
            let _ = keyboard.close();
        }
        if let Some(browser) = self.browser.take() {
            let _ = browser.close();
        }
        if let Some(pointer) = self.pointer.as_mut() {
            pointer.stop();
        }
        for process in self.processes.iter_mut().rev() {
            process.stop();
        }
    }
}
impl Native {
    fn bookmark_rows(&self) -> Result<Vec<Value>> {
        let path = self.profile.join("Default/Bookmarks");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let document: Value = serde_json::from_str(&text(&path)?)?;
        let mut rows = Vec::new();
        fn walk(node: &Value, rows: &mut Vec<Value>) {
            if node["type"] == "url" {
                rows.push(node.clone())
            }
            if let Some(children) = node["children"].as_array() {
                for child in children {
                    walk(child, rows)
                }
            }
        }
        if let Some(roots) = document["roots"].as_object() {
            for root in roots.values() {
                walk(root, &mut rows)
            }
        }
        Ok(rows)
    }
    fn control(
        &mut self,
        name: &str,
        role: &str,
        description: Option<&str>,
    ) -> Result<Option<Value>> {
        let rows = self.a11y.as_mut().ok_or("accessibility")?.snapshot()?;
        save(&self.out.join("bookmark-controls.json"), &json!(rows))?;
        let matching = rows
            .into_iter()
            .filter(|row| {
                row["name"] == name
                    && row["role"] == role
                    && row["pid"] == self.main["pid"]
                    && row["states"]["showing"] == true
                    && description.is_none_or(|value| row["description"] == value)
            })
            .collect::<Vec<_>>();
        ensure(
            matching.len() <= 1,
            format!("Ambiguous browser control {name}: {matching:?}"),
        )?;
        Ok(matching.into_iter().next())
    }
    fn activate(&mut self, name: &str, description: Option<&str>) -> Result<()> {
        let row = wait(
            &format!("actual bookmark {name}"),
            Duration::from_secs(15),
            || self.control(name, "button", description),
        )?;
        self.a11y
            .as_mut()
            .ok_or("accessibility")?
            .focus_captured(&row)?;
        self.key(&["-k", "space"])
    }
    fn click_accessible(&mut self, row: &Value) -> Result<()> {
        let (x, y, w, h) = self
            .a11y
            .as_mut()
            .ok_or("accessibility")?
            .bounds_captured(row)?;
        let native = self.current_main()?;
        let left = x as f64 + as_f64(&native["rect"], "x")? + as_f64(&native["window_rect"], "x")?;
        let top = y as f64 + as_f64(&native["rect"], "y")? + as_f64(&native["window_rect"], "y")?;
        save(
            &self.out.join("accessible-pointer-target.json"),
            &json!({"control":row,"bounds":[left,top,w,h]}),
        )?;
        self.pointer_click(left + (w / 2) as f64, top + (h / 2) as f64)
    }
    fn history_ui(&mut self) -> Result<Vec<Value>> {
        Ok(self.evaluate("(()=>{const roots=[document];while(roots.length){const root=roots.shift();const list=root.querySelector('history-list');if(list)return list.historyData_?.flatMap(row=>[row.url,...Object.keys(row.allTimestamps||{}).filter(value=>value.startsWith('http'))])||[];for(const node of root.querySelectorAll('*'))if(node.shadowRoot)roots.push(node.shadowRoot);}return null;})()")?.as_array().cloned().unwrap_or_default())
    }
    fn library(&mut self) -> Result<()> {
        let normal = format!(
            "{}/page?visit=normal",
            self.server.as_ref().ok_or("server")?.origin()
        );
        self.navigate(&normal)?;
        self.wait_eval("location.href", json!(normal), "normal history navigation")?;
        self.key(&["-M", "ctrl", "-k", "d", "-m", "ctrl"])?;
        wait("actual bookmark editor", Duration::from_secs(15), || {
            self.control("Done", "button", None)
        })?;
        self.capture("bookmark-add.png")?;
        self.activate("Done", None)?;
        let added = wait("actual bookmark persisted", Duration::from_secs(15), || {
            Ok(self
                .bookmark_rows()?
                .into_iter()
                .find(|row| row["url"] == normal))
        })?;
        self.checks.push("Native bookmark add commits exact current URL through actual editor and profile provider".into());
        self.key(&["-M", "ctrl", "-k", "d", "-m", "ctrl"])?;
        let entry = wait(
            "actual bookmark name editor",
            Duration::from_secs(15),
            || self.control("Bookmark name", "entry", None),
        )?;
        self.a11y
            .as_mut()
            .ok_or("accessibility")?
            .focus_captured(&entry)?;
        self.key(&["-M", "ctrl", "-k", "a", "-m", "ctrl"])?;
        self.key(&["Disposable bookmark"])?;
        self.activate("Done", None)?;
        let edited = wait(
            "captured bookmark edit persists",
            Duration::from_secs(15),
            || {
                Ok(self
                    .bookmark_rows()?
                    .into_iter()
                    .find(|row| row["id"] == added["id"] && row["name"] == "Disposable bookmark"))
            },
        )?;
        self.checks.push(
            "Native bookmark editor changes same bookmark identity and preserves exact URL".into(),
        );
        self.key(&["-M", "ctrl", "-k", "d", "-m", "ctrl"])?;
        self.activate("Remove", None)?;
        wait("captured bookmark removal", Duration::from_secs(15), || {
            Ok(self
                .bookmark_rows()?
                .iter()
                .all(|row| row["id"] != added["id"])
                .then_some(()))
        })?;
        self.checks.push(
            "Native bookmark Remove deletes captured bookmark without direct store mutation".into(),
        );
        self.navigate("brave://history")?;
        wait(
            "normal visit in actual history provider UI",
            Duration::from_secs(15),
            || Ok(self.history_ui()?.contains(&json!(normal)).then_some(())),
        )?;
        self.capture("normal-history.png")?;
        self.navigate(&normal)?;
        self.wait_eval(
            "location.href",
            json!(normal),
            "return to normal page for storage",
        )?;
        self.click_page("#set-marker")?;
        ensure(self.evaluate("document.cookie.includes('fixture_marker=normal') && localStorage.getItem('fixture_marker')==='normal'")?==true,"Normal storage marker absent")?;
        let existing = self
            .windows()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<HashSet<_>>();
        self.key(&[
            "-M", "ctrl", "-M", "shift", "-k", "n", "-m", "shift", "-m", "ctrl",
        ])?;
        let private = self.wait_window(
            |row| !existing.contains(&row["id"]),
            "actual private window",
        )?;
        self.capture("private-window-opening.png")?;
        let private_url = format!(
            "{}/page?visit=private&marker=private",
            self.server.as_ref().ok_or("server")?.origin()
        );
        self.key(&["-M", "ctrl", "-k", "l", "-m", "ctrl"])?;
        self.key(&[&private_url])?;
        self.key(&["-k", "Return"])?;
        let target = wait("actual private target", Duration::from_secs(15), || {
            Ok(self
                .targets()?
                .into_iter()
                .find(|row| row["url"] == private_url))
        })?;
        ensure(
            !target["browserContextId"].is_null()
                && target["browserContextId"] != self.target["browserContextId"],
            "Private browser context not distinct",
        )?;
        let session = self.cdp(
            "Target.attachToTarget",
            json!({"targetId":target["targetId"],"flatten":true}),
            None,
        )?["sessionId"]
            .as_str()
            .ok_or("private session")?
            .to_string();
        wait("private local page", Duration::from_secs(15), || {
            Ok(
                (self.evaluate_session("document.readyState", &session)? == "complete")
                    .then_some(()),
            )
        })?;
        ensure(
            self.evaluate_session(
                "document.cookie==='' && localStorage.getItem('fixture_marker')===null",
                &session,
            )? == true,
            "Private storage not isolated",
        )?;
        self.click_expression(
            "document.querySelector('#set-marker')",
            Some(&session),
            Some(&private),
        )?;
        wait(
            "private independent storage",
            Duration::from_secs(15),
            || {
                Ok((self.evaluate_session("document.cookie.includes('fixture_marker=private') && localStorage.getItem('fixture_marker')==='private'",&session)?==true).then_some(()))
            },
        )?;
        self.wait_capture(
            "document.querySelector('#status')",
            "private-window.png",
            Some(&session),
            Some(&private),
        )?;
        self.key(&[
            "-M", "ctrl", "-M", "shift", "-k", "w", "-m", "shift", "-m", "ctrl",
        ])?;
        wait("private window close", Duration::from_secs(15), || {
            Ok(self
                .windows()?
                .iter()
                .all(|row| row["id"] != private["id"])
                .then_some(()))
        })?;
        ensure(self.evaluate("document.cookie.includes('fixture_marker=normal') && localStorage.getItem('fixture_marker')==='normal'")?==true,"Normal storage marker changed")?;
        self.checks.push("Native private window has distinct browser context and isolated real cookies/local storage".into());
        let sentinel = format!(
            "{}/page?visit=after-private",
            self.server.as_ref().ok_or("server")?.origin()
        );
        self.navigate(&sentinel)?;
        self.wait_eval(
            "location.href",
            json!(sentinel),
            "post-private normal visit",
        )?;
        self.navigate("brave://history")?;
        let observed = wait(
            "actual history provider after private window close",
            Duration::from_secs(15),
            || {
                let rows = self.history_ui()?;
                Ok(rows.contains(&json!(sentinel)).then_some(rows))
            },
        )?;
        save(
            &self.out.join("history-provider-observed.json"),
            &json!({"normal":normal,"private":private_url,"sentinel":sentinel,"rows":observed}),
        )?;
        ensure(
            !observed.contains(&json!(private_url)) && observed.contains(&json!(normal)),
            "Private history leaked to normal provider",
        )?;
        self.capture("private-history-isolation.png")?;
        let menu = wait(
            "actual captured application menu button",
            Duration::from_secs(15),
            || self.control("Brave", "button", Some("Customize and control Brave")),
        )?;
        self.click_accessible(&menu)?;
        let exit = wait(
            "actual browser Exit menu item",
            Duration::from_secs(15),
            || self.control("Exit", "menu item", None),
        )?;
        self.click_accessible(&exit)?;
        wait(
            "native browser quit and profile flush",
            Duration::from_secs(15),
            || {
                Ok(self
                    .browser
                    .as_mut()
                    .ok_or("browser")?
                    .exited()?
                    .then_some(()))
            },
        )?;
        let persisted = crate::profile::history_urls(&self.profile)?;
        ensure(
            persisted.contains(&normal)
                && persisted.contains(&sentinel)
                && !persisted.contains(&private_url),
            "Private history leaked to durable history",
        )?;
        self.checks.push("Private visit remains absent from actual normal history UI and durable history after native quit".into());
        save(
            &self.out.join("library-outcomes.json"),
            &json!({"added":added,"edited":edited,"removedId":added["id"],"privateWindow":private,"privateTarget":target,"normalHistory":persisted,"providerHistory":observed}),
        )?;
        self.finish_result()
    }
    fn permission_snapshot(&mut self, name: &str) -> Result<Vec<Value>> {
        let a11y = self.a11y.as_mut().ok_or("accessibility")?;
        let rows = a11y.snapshot()?;
        let start = Instant::now();
        let owners = crate::accessibility::Observer {
            provider: a11y,
            clock: || start.elapsed().as_secs_f64(),
        }
        .diagnostics()?;
        save(
            &self.out.join(format!("{name}-owners.json")),
            &json!(owners),
        )?;
        save(&self.out.join(format!("{name}.json")), &json!(rows))?;
        Ok(rows)
    }
    fn permission_button(&mut self, name: &str, rows: Option<Vec<Value>>) -> Result<Option<Value>> {
        let rows = match rows {
            Some(rows) => rows,
            None => self.permission_snapshot("permission-current")?,
        };
        let found = rows
            .into_iter()
            .filter(|row| {
                row["states"]["showing"] == true
                    && row["pid"] == self.main["pid"]
                    && row["role"] == "button"
                    && row["name"] == name
            })
            .collect::<Vec<_>>();
        ensure(
            found.len() <= 1,
            format!("Ambiguous permission button {name}"),
        )?;
        Ok(found.into_iter().next())
    }
    fn permission_activate(&mut self, row: &Value) -> Result<()> {
        self.a11y
            .as_mut()
            .ok_or("accessibility")?
            .focus_captured(row)?;
        self.key(&["-k", "space"])
    }
    fn permission_request(&mut self, decision: &str, expected: &str) -> Result<Value> {
        ensure(
            self.evaluate("Notification.permission")? == "default",
            "Permission not default before request",
        )?;
        self.click_page("#permission")?;
        let row = wait(
            &format!("actual origin notification {decision} control"),
            Duration::from_secs(15),
            || {
                let rows =
                    self.permission_snapshot(&format!("notification-{expected}-controls"))?;
                let found = self.permission_button(decision, Some(rows.clone()))?;
                if found.is_some() {
                    let label = format!(
                        "{} wants to: Show notifications",
                        self.server.as_ref().ok_or("server")?.origin()
                    );
                    ensure(
                        rows.iter()
                            .any(|row| row["role"] == "alert" && row["name"] == label),
                        "Origin notification prompt absent",
                    )?;
                }
                Ok(found)
            },
        )?;
        self.capture(&format!("notification-{expected}-prompt.png"))?;
        self.permission_activate(&row)?;
        wait(
            &format!("actual origin notification {expected}"),
            Duration::from_secs(15),
            || {
                Ok(
                    (self.evaluate("document.querySelector('#status').textContent")? == expected
                        && self.evaluate("Notification.permission")? == expected)
                        .then_some(()),
                )
            },
        )?;
        self.capture(&format!("notification-{expected}.png"))?;
        Ok(row)
    }
    fn permission_reset(&mut self) -> Result<()> {
        let site = wait(
            "site controls after prompt closes",
            Duration::from_secs(15),
            || self.permission_button("View site information", None),
        )?;
        self.permission_activate(&site)?;
        let rows = self.permission_snapshot("site-permission-controls")?;
        let origin = self.server.as_ref().ok_or("server")?.origin();
        let host = origin.strip_prefix("http://").unwrap_or(origin);
        ensure(
            rows.iter()
                .any(|row| row["role"] == "alert" && row["name"] == host),
            "Site controls alert absent",
        )?;
        self.capture("site-permission-controls.png")?;
        let reset = self
            .permission_button("Reset permission", Some(rows))?
            .ok_or("Reset permission button")?;
        self.permission_activate(&reset)?;
        wait(
            "native origin permission reset",
            Duration::from_secs(15),
            || Ok((self.evaluate("Notification.permission")? == "default").then_some(())),
        )?;
        self.key(&["-k", "Escape"])?;
        self.key(&["-M", "ctrl", "-k", "r", "-m", "ctrl"])?;
        wait(
            "actual page reload after permission reset",
            Duration::from_secs(15),
            || {
                Ok(
                    (self.evaluate("document.querySelector('#status')?.textContent")?
                        == "No permission requested"
                        && self.evaluate("Notification.permission")? == "default")
                        .then_some(()),
                )
            },
        )
    }
    fn permissions(&mut self) -> Result<()> {
        let denied = self.permission_request("Block", "denied")?;
        self.checks.push("Real notification prompt denial updates requesting page and captured origin permission".into());
        self.permission_reset()?;
        self.checks.push("Actual site controls reset denied notification permission to default without a debugger grant".into());
        let granted = self.permission_request("Allow", "granted")?;
        self.checks.push(
            "Real captured-origin notification Allow updates provider and requesting page".into(),
        );
        self.permission_reset()?;
        self.checks.push(
            "Actual site controls revoke granted notification permission back to default".into(),
        );
        save(
            &self.out.join("notification-permission-result.json"),
            &json!({"origin":self.server.as_ref().unwrap().origin(),"denied":denied,"granted":granted,"finalPermission":self.evaluate("Notification.permission")?}),
        )?;
        self.finish_result()
    }
    fn page_fullscreen(&mut self) -> Result<()> {
        self.click_page("#fullscreen")?;
        wait("page fullscreen request", Duration::from_secs(15), || {
            Ok((self.evaluate("!!document.fullscreenElement")? == true).then_some(()))
        })?;
        wait(
            "page fullscreen native state",
            Duration::from_secs(15),
            || Ok((self.current_main()?["fullscreen_mode"] == 1).then_some(())),
        )?;
        self.capture("page-fullscreen-before-readback.png")?;
        let native = self.current_main()?;
        let layout = self.cdp(
            "Page.getLayoutMetrics",
            json!({}),
            Some(&self.session.clone()),
        )?;
        let dom = self.evaluate("({width:innerWidth,height:innerHeight,dpr:devicePixelRatio})")?;
        save(
            &self.out.join("page-fullscreen-before-readback.json"),
            &json!({"native":native,"layout":layout,"dom":dom}),
        )?;
        self.wait_capture(
            "document.querySelector('#sample')",
            "page-fullscreen.png",
            None,
            None,
        )?;
        self.key(&["-k", "Escape"])?;
        wait("page fullscreen Escape", Duration::from_secs(15), || {
            Ok((self.evaluate("!!document.fullscreenElement")? == false
                && self.current_main()?["fullscreen_mode"] == 0)
                .then_some(()))
        })?;
        ensure(
            self.evaluate("document.hasFocus()")? == true,
            "Input missing after page fullscreen",
        )?;
        self.checks.push("Actual page gesture fullscreen and native Escape reconcile page/native state and input".into());
        self.finish_result()
    }
    fn overwrite_confirmation(
        &mut self,
        chooser: &Value,
        existing: &HashSet<Value>,
        name: &str,
    ) -> Result<Value> {
        let question = wait(
            "real focused portal existing-target confirmation",
            Duration::from_secs(15),
            || {
                let rows = self
                    .windows()?
                    .into_iter()
                    .filter(|row| !existing.contains(&row["id"]))
                    .collect::<Vec<_>>();
                ensure(rows.len() <= 1, "Ambiguous overwrite confirmation")?;
                Ok(rows
                    .into_iter()
                    .find(|row| row["focused"] == true && row["visible"] == true))
            },
        )?;
        let facts = self.portal_facts.as_ref().ok_or("portal facts")?;
        ensure(
            question["pid"] == facts["backendPid"]
                && question["lumen_relationships"]["parent"] == chooser["id"]
                && question["id"] != chooser["id"],
            "Portal confirmation relationship wrong",
        )?;
        save(
            &self.out.join(format!("overwrite-{name}-tree.json")),
            &self.tree()?,
        )?;
        self.capture(&format!("overwrite-{name}.png"))?;
        Ok(question)
    }
    fn overwrite(&mut self) -> Result<()> {
        let target = self.downloads.join("report.html");
        fs::write(&target, "original disposable contents")?;
        let original = hash(&fs::read(&target)?);
        let chooser = self.open_save()?;
        let existing = self
            .windows()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<HashSet<_>>();
        self.choose_path(&target, &chooser, true)?;
        let question = self.overwrite_confirmation(&chooser, &existing, "cancel")?;
        ensure(
            hash(&fs::read(&target)?) == original,
            "Overwrite changed target before confirmation",
        )?;
        save(
            &self.out.join("overwrite-confirmation-tree.json"),
            &self.tree()?,
        )?;
        self.capture("overwrite-confirmation.png")?;
        self.key(&["-k", "Escape"])?;
        wait(
            "actual portal overwrite Cancel",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != question["id"])
                    .then_some(()))
            },
        )?;
        ensure(
            self.windows()?.iter().any(|row| row["id"] == chooser["id"])
                && hash(&fs::read(&target)?) == original,
            "Overwrite cancel did not preserve chooser and target",
        )?;
        self.key(&["-k", "Escape"])?;
        wait(
            "chooser cancellation after overwrite refusal",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != chooser["id"])
                    .then_some(()))
            },
        )?;
        wait(
            "page focus after overwrite refusal",
            Duration::from_secs(15),
            || Ok((self.evaluate("document.hasFocus()")? == true).then_some(())),
        )?;
        self.checks.push("Real portal overwrite Cancel preserves exact existing target hash and returns chooser/page focus".into());
        let chooser = self.open_save()?;
        let existing = self
            .windows()?
            .into_iter()
            .map(|row| row["id"].clone())
            .collect::<HashSet<_>>();
        self.choose_path(&target, &chooser, true)?;
        let question = self.overwrite_confirmation(&chooser, &existing, "replace")?;
        ensure(
            hash(&fs::read(&target)?) == original,
            "Overwrite changed target before Replace",
        )?;
        self.key(&["-M", "alt", "-k", "r", "-m", "alt"])?;
        wait(
            "explicit native portal Replace",
            Duration::from_secs(15),
            || {
                Ok(self
                    .windows()?
                    .iter()
                    .all(|row| row["id"] != question["id"] && row["id"] != chooser["id"])
                    .then_some(()))
            },
        )?;
        wait(
            "captured target replaced after confirmation",
            Duration::from_secs(15),
            || Ok((target.exists() && hash(&fs::read(&target)?) != original).then_some(())),
        )?;
        let bytes = fs::read(&target)?;
        ensure(
            bytes
                .windows(b"Disposable local page".len())
                .any(|row| row == b"Disposable local page"),
            "Replaced target content missing",
        )?;
        self.navigate("brave://downloads")?;
        let complete = wait(
            "actual saved-page provider complete after Replace",
            Duration::from_secs(15),
            || {
                Ok(self.ui_downloads()?.into_iter().find(|row| {
                    row["filePath"] == target.display().to_string() && row["state"] == 2
                }))
            },
        )?;
        self.wait_capture(
            &Self::download_control(&complete["id"], "#content")?,
            "overwrite-completed-download.png",
            None,
            None,
        )?;
        save(
            &self.out.join("overwrite-result.json"),
            &json!({"target":target,"beforeSha256":original,"afterSha256":hash(&bytes),"bytes":bytes.len(),"download":complete,"portal":self.portal_facts}),
        )?;
        self.checks.push("Explicit native portal Replace commits exact captured target and completed provider record after confirmation".into());
        self.finish_result()
    }
}
impl AccessibilityHost for Native {
    fn launch(
        &mut self,
        command: &[String],
        log: &str,
        _environment: &BTreeMap<String, String>,
    ) -> Result<u32> {
        Native::launch(self, command, log)
    }
    fn wait_name(&mut self, address: &str, name: &str, _owner_pid: u32) -> Result<()> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let builder = zbus::connection::Builder::address(address)?;
        let connection = runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(1), builder.build()).await
        })??;
        wait(name, Duration::from_secs(15), || {
            let connection = &connection;
            let owned = name.to_string();
            let result = runtime.block_on(async {
                tokio::time::timeout(Duration::from_millis(500), async move {
                    let proxy = zbus::Proxy::new(
                        connection,
                        "org.freedesktop.DBus",
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus",
                    )
                    .await?;
                    proxy
                        .call::<_, _, bool>("NameHasOwner", &(owned.as_str(),))
                        .await
                })
                .await
            });
            Ok(result
                .ok()
                .and_then(std::result::Result::ok)
                .filter(|v| *v)
                .map(|_| ()))
        })
    }
}
impl PortalHost for Native {
    fn launch(
        &mut self,
        command: &[String],
        log: &str,
        environment: &BTreeMap<String, String>,
    ) -> Result<u32> {
        let file = File::create(self.out.join(log))?;
        let mut proc = Command::new(&command[0]);
        proc.args(&command[1..])
            .env_clear()
            .envs(environment)
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file));
        unsafe {
            proc.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let child = proc.spawn()?;
        let pid = child.id();
        self.processes.push(Managed(child));
        Ok(pid)
    }
    fn wait_socket(&mut self, path: &Path, _owner_pid: u32) -> Result<()> {
        wait("owned chooser bus", Duration::from_secs(15), || {
            Ok(path.exists().then_some(()))
        })
    }
    fn wait_name(&mut self, address: &str, name: &str, pid: u32) -> Result<()> {
        <Native as AccessibilityHost>::wait_name(self, address, name, pid)
    }
}
fn chooser_pixel([r, g, b]: [u8; 3], portal: bool) -> bool {
    let lo = r.min(g).min(b);
    let hi = r.max(g).max(b);
    (lo > 225 && hi - lo < 8)
        || (portal && b > r.saturating_add(60) && b > g.saturating_add(20) && b > 120)
}
pub fn run(options: Options) -> Result<()> {
    let mut fixture = Native::new(options)?;
    fixture.start()?;
    fixture.common()?;
    match fixture.opt.workflow {
        Workflow::Basic => fixture.basic(),
        Workflow::NewSave => fixture.new_save(),
        Workflow::Downloads => fixture.downloads(),
        Workflow::Library => fixture.library(),
        Workflow::Permissions => fixture.permissions(),
        Workflow::PageFullscreen => fixture.page_fullscreen(),
        Workflow::Overwrite => fixture.overwrite(),
        Workflow::KeyboardSave => fixture.keyboard_save(),
    }
}
