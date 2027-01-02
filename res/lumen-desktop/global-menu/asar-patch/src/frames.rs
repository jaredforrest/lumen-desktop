pub(super) fn count(data: &[u8], needle: &[u8]) -> usize {
    let mut total = 0;
    let mut pos = 0;
    while let Some(found) = data[pos..]
        .windows(needle.len())
        .position(|part| part == needle)
    {
        total += 1;
        pos += found + needle.len();
    }
    total
}

pub(super) fn replace(data: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(found) = data[pos..]
        .windows(needle.len())
        .position(|part| part == needle)
    {
        out.extend_from_slice(&data[pos..pos + found]);
        out.extend_from_slice(replacement);
        pos += found + needle.len();
    }
    out.extend_from_slice(&data[pos..]);
    out
}

pub(super) fn native_window_frames(data: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let variants: [(&[u8], &[u8], &[u8], &[u8], &[u8], &[u8]); 5] = [
        (b"titleBarStyle:`hidden`,titleBarOverlay:j9(r)",
         b"n.setTitleBarOverlay(j9(t))",
         b"if(process.platform!==`win32`&&process.platform!==`linux`||t!==`primary`",
         b"titleBarStyle:`default`,titleBarOverlay:!1",
         b"(process.platform!==`linux`&&n.setTitleBarOverlay(j9(t)))",
         b"if(process.platform!==`win32`||t!==`primary`"),
        (b"titleBarStyle:\"hidden\",titleBarOverlay:eAy(n)",
         b"r.setTitleBarOverlay(eAy(t))",
         b"if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
         b"titleBarStyle:\"default\",titleBarOverlay:!1",
         b"(process.platform!==\"linux\"&&r.setTitleBarOverlay(eAy(t)))",
         b"if(\"win32\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)"),
        (b"titleBarStyle:\"hidden\",titleBarOverlay:eYW(i)",
         b"r.setTitleBarOverlay(eYW(t))",
         b"if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
         b"titleBarStyle:\"default\",titleBarOverlay:!1",
         b"(process.platform!==\"linux\"&&r.setTitleBarOverlay(eYW(t)))",
         b"if(\"win32\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)"),
        (b"titleBarStyle:\"hidden\",titleBarOverlay:eVY(i)",
         b"r.setTitleBarOverlay(eVY(t))",
         b"if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
         b"titleBarStyle:\"default\",titleBarOverlay:!1",
         b"(process.platform!==\"linux\"&&r.setTitleBarOverlay(eVY(t)))",
         b"if(\"win32\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)"),
        (b"titleBarStyle:\"hidden\",titleBarOverlay:eVJ(i)",
         b"r.setTitleBarOverlay(eVJ(t))",
         b"if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
         b"titleBarStyle:\"default\",titleBarOverlay:!1",
         b"(process.platform!==\"linux\"&&r.setTitleBarOverlay(eVJ(t)))",
         b"if(\"win32\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)"),
    ];
    let mut result = None;
    for (overlay, zoom, sync, overlay_out, zoom_out, sync_out) in variants {
        if count(data, overlay) == 0 {
            continue;
        }
        if result.is_some()
            || count(data, overlay) != 2
            || count(data, zoom) != 1
            || count(data, sync) != 1
        {
            return Err("Unsupported Codex window-overlay implementation".into());
        }
        let output = replace(data, overlay, overlay_out);
        let output = replace(&output, zoom, zoom_out);
        result = Some(replace(&output, sync, sync_out));
    }
    Ok(result)
}
