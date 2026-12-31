use super::*;

fn verify(
    modified: &str,
    original: &str,
    specs: [(&str, &str); 2],
    properties: &str,
    had_id: bool,
) -> Result<()> {
    let mut roundtrip = modified.to_owned();
    for (name, expr) in specs {
        roundtrip = roundtrip.replacen(
            &format!("source: root.fixturePinned{name} || ({expr})"),
            &format!("source: {expr}"),
            1,
        )
    }
    roundtrip = roundtrip
        .replace(
            "root.active && !root.fixtureHold && picture.visible",
            "root.active && picture.visible",
        )
        .replace(
            "root.active && !root.fixtureHold && root.media",
            "root.active && root.media",
        )
        .replacen(properties, "", 1);
    if had_id {
        roundtrip = roundtrip
            .replacen("id:fixtureImage", "id:previewImage", 1)
            .replace("fixtureImage.source", "previewImage.source")
            .replace(
                "sourceObjects:[fixtureImage,player]",
                "sourceObjects:[previewImage,player]",
            )
    } else {
        roundtrip = roundtrip.replacen("            id:fixtureImage\n", "", 1)
    }
    ensure(roundtrip == original, "FilePreview probe roundtrip")?;
    Ok(())
}

fn expose_image(mut modified: String, had_id: bool) -> String {
    if had_id {
        modified = modified
            .replacen("id:previewImage", "id:fixtureImage", 1)
            .replace("previewImage.source", "fixtureImage.source")
            .replace(
                "sourceObjects:[previewImage,player]",
                "sourceObjects:[fixtureImage,player]",
            )
    } else {
        modified = modified.replacen(
            "        Image {\n",
            "        Image {\n            id:fixtureImage\n",
            1,
        )
    }
    modified = modified
        .replace(
            "root.active && picture.visible",
            "root.active && !root.fixtureHold && picture.visible",
        )
        .replace(
            "root.active && root.media",
            "root.active && !root.fixtureHold && root.media",
        );
    modified
}

pub(super) fn patch_preview(path: &Path) -> Result<(String, String)> {
    let original = fs::read_to_string(path)?;
    let header = "    property var result:";
    ensure(
        original.matches(header).count() == 1,
        "FilePreview result field changed",
    )?;
    let properties = "    property bool fixtureHold:true\n    property string fixturePinnedImage:\"\"\n    property \
        string fixturePinnedMedia:\"\"\n    readonly property int fixtureImageStatus:fixtureImage.status\n    readonly \
        property int fixtureDuration:player.duration\n    readonly property string \
        fixtureSource:player.source.toString() || fixtureImage.source.toString()\n    readonly property bool \
        fixturePlaying:player.playing\n    readonly property bool \
        fixtureStopped:player.playbackState===MediaPlayer.StoppedState\n";
    let mut modified = original.replacen(header, &format!("{properties}{header}"), 1);
    let had_id = modified.contains("id:previewImage");
    modified = expose_image(modified, had_id);

    let specs = [
        (
            "Image",
            "root.active && !root.fixtureHold && picture.visible ? root.result.uri || \"\" : \"\"",
        ),
        (
            "Media",
            "root.active && !root.fixtureHold && root.media ? root.result.uri || \"\" : \"\"",
        ),
    ];
    for (name, expr) in specs {
        let needle = format!("source: {expr}");
        ensure(
            modified.matches(&needle).count() == 1,
            format!("Missing {name} source expression"),
        )?;
        modified = modified.replacen(
            &needle,
            &format!("source: root.fixturePinned{name} || ({expr})"),
            1,
        )
    }
    ensure(
        modified.matches("!root.fixtureHold").count() == 2,
        "Preview hold probes changed",
    )?;
    verify(&modified, &original, specs, properties, had_id)?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    fs::write(path, &modified)?;
    Ok((original, modified))
}
