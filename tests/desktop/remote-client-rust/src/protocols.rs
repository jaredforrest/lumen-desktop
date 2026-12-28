use crate::{
    Result,
    harness::{Harness, ensure, nodes, pause, s, save, wait},
};
use serde_json::{Value, json};
use std::{
    env,
    ffi::OsString,
    fs,
    net::TcpStream,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
fn args(values: &[String]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}
const REMOTE_TEXT: &str =
    "remote café — Ελληνικά 漢字 العربية 🌍\ncombining\te\u{301}\n\nfinal line\n";
const LOCAL_TEXT: &str =
    "local naïve € → 日本語 עברית 🧭\ncombining\ta\u{308}\n\nlast local line\n";
mod display;
pub use display::target;
mod vnc;
use vnc::vnc;
mod rdp;
use rdp::rdp;
mod rdp_clipboard;
use rdp_clipboard::rdp_clipboard;
mod text;
use text::text_clipboard;
mod viewer;
use viewer::interactions;
mod ssh;
use ssh::ssh;
mod legacy;
use legacy::legacy_clipboard;
pub fn run(f: &mut Harness) -> Result<()> {
    match f.o.protocol.as_str() {
        "vnc" => vnc(f),
        "rdp" => rdp(f),
        "ssh" => ssh(f),
        _ => Err("Unknown remote protocol".into()),
    }
}
fn negative_identity(f: &mut Harness, needle: &str) -> Result<Value> {
    let row = wait("explicit peer identity rejection", || {
        Ok(f.semantics()?
            .into_iter()
            .find(|row| row["name"].as_str().unwrap_or("").contains(needle)))
    })?;
    ensure(
        !f.log("remmina.log").contains("Connect signal emitted"),
        "Wrong peer authenticated",
    )?;
    ensure(
        !f.semantics()?
            .iter()
            .any(|row| row["role"] == "password text"),
        "Unverified peer requested credentials",
    )?;
    Ok(row)
}
fn reconnect_password(f: &mut Harness, log: &str, success: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end && !f.log(log).contains(success) {
        if f.semantics()?
            .iter()
            .any(|row| row["role"] == "password text")
        {
            let password = f.password.clone();
            f.password(&password)?;
        }
        pause(150);
    }
    ensure(
        f.log(log).contains(success),
        "Manual reconnect did not authenticate",
    )
}
fn viewer_workflow(f: &mut Harness) -> Result<()> {
    if f.o.scenario == "text-clipboard" {
        text_clipboard(f)
    } else {
        interactions(f)
    }
}
fn focus_app(f: &Harness, app: &str) -> Result<Value> {
    let node = wait("interaction window mapping", || {
        Ok(nodes(&f.tree()?)
            .into_iter()
            .find(|node| node["app_id"] == app))
    })?;
    let id = node["id"].as_u64().ok_or("Interaction window identity")?;
    f.ipc(&[&format!("[con_id={id}] focus")])?;
    Ok(node)
}
fn chord(f: &mut Harness, key: &str) -> Result<()> {
    let keyboard = f.keyboard.as_mut().ok_or("Keyboard")?;
    // Remote protocols forward modifier keyvals; a local GDK mask alone is insufficient.
    keyboard.send("k", 29, 1)?;
    keyboard.key(&["-M", "ctrl", "-k", key, "-m", "ctrl"])?;
    keyboard.send("k", 29, 0)?;
    Ok(())
}
fn focus_viewer(f: &mut Harness) -> Result<()> {
    focus_app(f, "org.remmina.Remmina")?;
    let row = wait("remote drawing surface", || {
        Ok(f.semantics()?
            .into_iter()
            .find(|row| row["role"] == "drawing area" && row["states"]["focusable"] == true))
    })?;
    f.focus(&row)
}
fn fullscreen_key(f: &mut Harness) -> Result<()> {
    let keyboard = f.keyboard.as_mut().ok_or("Keyboard")?;
    keyboard.send("k", 88, 1)?;
    keyboard.key(&["-k", "f"])?;
    keyboard.send("k", 88, 0)?;
    Ok(())
}
fn clipboard_text_matches(actual: &str, expected: &str, rdp_newlines: bool) -> bool {
    // CF_UNICODETEXT uses CR/LF. Permit only this whole-string transformation;
    // raw receipts, combining sequences, whitespace and all codepoints stay intact.
    actual == expected
        || (rdp_newlines && !expected.contains('\r') && actual == expected.replace('\n', "\r\n"))
}
fn paste_until(f: &mut Harness, local: bool, expected: &str) -> Result<bool> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        chord(f, "a")?;
        chord(f, "v")?;
        pause(100);
        let state = if local {
            f.target_named("org.lumen.LocalTarget")?
        } else {
            f.safe_target()?
        };
        if clipboard_text_matches(
            state["text"].as_str().ok_or("Document text")?,
            expected,
            !local && f.o.protocol == "rdp" && f.o.scenario == "text-clipboard",
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod text_contract_tests {
    use super::clipboard_text_matches;
    #[test]
    fn only_explicit_rdp_whole_string_crlf_conversion_is_permitted() {
        let expected = "café\te\u{301} 漢 🌍\n\nend\n";
        let wire = expected.replace('\n', "\r\n");
        assert!(clipboard_text_matches(expected, expected, false));
        assert!(clipboard_text_matches(&wire, expected, true));
        assert!(!clipboard_text_matches(&wire, expected, false));
        for damaged in [
            expected.trim_end().to_owned(),
            expected.replace('\t', " "),
            expected.replace("e\u{301}", "é"),
            expected.replacen('\n', "\r\n", 1),
            expected.replace("\n\n", "\n"),
            expected.replace('🌍', "?"),
        ] {
            assert!(!clipboard_text_matches(&damaged, expected, true));
        }
    }
}
