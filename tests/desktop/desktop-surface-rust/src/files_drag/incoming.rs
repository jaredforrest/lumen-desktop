use super::*;

pub(super) fn check_copy(
    f: &mut Fixture,
    folder: &std::path::Path,
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    name: &str,
    original: &std::path::Path,
) -> Result<()> {
    wait_true("actual file-job copy", || {
        Ok(folder.join(name).exists() && state(f, qml)?["working"] == false)
    })?;
    require(
        fs::read(folder.join(name))? == fs::read(original)?,
        "Copy payload differs",
    )?;
    require(
        peer(f, peer_qml)?["action"] == 1,
        "Copy offer did not finish as Copy",
    )?;
    Ok(())
}

pub(super) fn check_refusal(
    f: &mut Fixture,
    folder: &std::path::Path,
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    action: u32,
    name: &str,
) -> Result<()> {
    require(
        !folder.join(name).exists()
            && peer(f, peer_qml)?["action"] == 0
            && state(f, qml)?["working"] == false,
        format!("Unsupported action{action} caused a copy side effect"),
    )?;
    Ok(())
}

pub(super) fn actions(
    f: &mut Fixture,
    (folder, incoming): (&std::path::Path, &std::path::Path),
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    gtk: bool,
    ledger: &mut Ledger,
) -> Result<()> {
    for (name, action) in [
        ("move-only.txt", 2),
        ("link-only.txt", 4),
        ("copy space # café.txt", 1),
    ] {
        let original = incoming.join(name);
        fs::write(&original, format!("disposable {name}"))?;
        let uri = file_uri(&original);
        let receipt = offer(
            f,
            (qml, peer_qml),
            name,
            crate::files_drag::Transfer {
                payload: &uri,
                mime: "text/uri-list",
                action,
            },
            crate::files_drag::DropPlan::default(),
        )?;
        // GTK's pinned Wayland backend maps GDK_LINK to the native Copy action.
        let copies = action == 1 || (gtk && action == 4);
        if copies {
            ledger.expected_jobs += 1;
            incoming::check_copy(f, folder, (qml, peer_qml), name, &original)?;
        } else {
            incoming::check_refusal(f, folder, (qml, peer_qml), action, name)?;
        }
        require(
            fs::read_to_string(&original)? == format!("disposable {name}"),
            "Incoming native drop changed source",
        )?;
        ledger
            .source_snapshots
            .push((original, format!("disposable {name}")));
        ledger
            .results
            .push(json!({"case":"incoming","requested_action":action,
                    "gtk_link_translates_to_copy":gtk && action==4,"receipt":receipt,
                    "destination_exists":folder.join(name).exists(),"source_retained":true}));
    }
    Ok(())
}

pub(super) fn cancel(
    f: &mut Fixture,
    folder: &std::path::Path,
    incoming: &std::path::Path,
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    ledger: &mut Ledger,
) -> Result<()> {
    let canceled = incoming.join("escape.txt");
    fs::write(&canceled, "retained after Escape")?;
    let receipt = offer(
        f,
        (qml, peer_qml),
        "escape",
        crate::files_drag::Transfer {
            payload: &file_uri(&canceled),
            mime: "text/uri-list",
            action: 1,
        },
        crate::files_drag::DropPlan {
            target: None,
            cancel: true,
            spring: None,
        },
    )?;
    require(
        receipt["peer"]["action"] == 0 && !folder.join("escape.txt").exists(),
        "Escape accepted or copied a native offer",
    )?;
    ledger.results.push(receipt);
    ledger
        .source_snapshots
        .push((canceled, "retained after Escape".into()));
    Ok(())
}

pub(super) fn invalid(
    f: &mut Fixture,
    folder: &std::path::Path,
    incoming: &std::path::Path,
    (qml, peer_qml): (&std::path::Path, &std::path::Path),
    ledger: &mut Ledger,
) -> Result<()> {
    let opaque = incoming.join("non-uri.txt");
    fs::write(&opaque, "opaque source retained")?;
    for (label, payload, mime) in [
        ("non-uri-mime", file_uri(&opaque), "text/plain"),
        ("malformed-uri", "not a URI".to_owned(), "text/uri-list"),
        (
            "relative-file-uri",
            "file:relative-path".to_owned(),
            "text/uri-list",
        ),
        (
            "remote-authority",
            file_uri(&opaque).replacen("file:///", "file://remote.invalid/", 1),
            "text/uri-list",
        ),
        (
            "remote-scheme",
            "https://remote.invalid/nope".to_owned(),
            "text/uri-list",
        ),
    ] {
        let receipt = offer(
            f,
            (qml, peer_qml),
            label,
            crate::files_drag::Transfer::copy(&payload, mime),
            crate::files_drag::DropPlan::default(),
        )?;
        if receipt["peer"]["action"] == 1 {
            wait_true("invalid URI consumer error", || {
                Ok(state(f, qml)?["error"]
                    .as_str()
                    .is_some_and(|e| !e.is_empty()))
            })?;
        } else {
            require(
                receipt["peer"]["action"] == 0,
                "Unsupported MIME unexpectedly negotiated another action",
            )?;
        }
        require(
            !folder.join("non-uri.txt").exists(),
            "Invalid/non-URI offer copied a source",
        )?;
        ledger
            .results
            .push(json!({"receipt":receipt,"consumer_error":state(f,qml)?["error"]}));
    }
    ledger
        .source_snapshots
        .push((opaque, "opaque source retained".into()));
    Ok(())
}
