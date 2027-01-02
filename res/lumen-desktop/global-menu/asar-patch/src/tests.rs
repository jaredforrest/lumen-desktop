use super::frames::{count, replace};
use super::*;
#[test]
fn supports_frame_layouts_and_rejects_partial_matches() {
    for (overlay, zoom, sync) in [
        (
            "titleBarStyle:`hidden`,titleBarOverlay:j9(r)",
            "n.setTitleBarOverlay(j9(t))",
            "if(process.platform!==`win32`&&process.platform!==`linux`||t!==`primary`",
        ),
        (
            "titleBarStyle:\"hidden\",titleBarOverlay:eAy(n)",
            "r.setTitleBarOverlay(eAy(t))",
            "if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
        ),
        (
            "titleBarStyle:\"hidden\",titleBarOverlay:eYW(i)",
            "r.setTitleBarOverlay(eYW(t))",
            "if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
        ),
        (
            "titleBarStyle:\"hidden\",titleBarOverlay:eVY(i)",
            "r.setTitleBarOverlay(eVY(t))",
            "if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
        ),
        (
            "titleBarStyle:\"hidden\",titleBarOverlay:eVJ(i)",
            "r.setTitleBarOverlay(eVJ(t))",
            "if(\"win32\"!==process.platform&&\"linux\"!==process.platform||\"primary\"!==t&&\"detached\"!==t)",
        ),
    ] {
        let source = format!("{overlay};{overlay};{zoom};{sync}");
        let patched = native_window_frames(source.as_bytes()).unwrap().unwrap();
        assert_eq!(count(&patched, overlay.as_bytes()), 0);
        assert_eq!(count(&patched, b"titleBarOverlay:!1"), 2);
        assert!(native_window_frames(format!("{overlay};{zoom};{sync}").as_bytes()).is_err());
        assert!(native_window_frames(format!("{overlay};{overlay};{sync}").as_bytes()).is_err());
    }
    assert!(native_window_frames(b"unrelated source").unwrap().is_none());
}
#[test]
fn replacement_counts_are_exact() {
    assert_eq!(count(b"ababa", b"aba"), 1);
    assert_eq!(replace(b"foo foo", b"foo", b"bar"), b"bar bar");
}
#[test]
fn refuses_unrecognized_archive() {
    assert!(patch(b"bad", false).is_err());
}
#[test]
fn rewrites_bootstrap_and_integrity() {
    let source = b"original bootstrap";
    let header = json!({"files": {".vite": {"files": {"build": {"files": {
        "early-bootstrap.js": {"offset": "0", "size": source.len(), "integrity": {"blockSize": 4}}
    }}}}}});
    let serialized = serde_json::to_vec(&header).unwrap();
    let mut payload = Vec::new();
    payload.extend_from_slice(&(serialized.len() as u32).to_le_bytes());
    payload.extend_from_slice(&serialized);
    while payload.len() % 4 != 0 {
        payload.push(0);
    }
    let mut archive = Vec::new();
    archive.extend_from_slice(&4u32.to_le_bytes());
    archive.extend_from_slice(&((payload.len() + 4) as u32).to_le_bytes());
    archive.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    archive.extend_from_slice(&payload);
    archive.extend_from_slice(source);
    let result = patch(&archive, false).unwrap();
    let output_header: Value =
        serde_json::from_slice(&result[16..16 + word(&result, 12).unwrap()]).unwrap();
    let node = &output_header["files"][".vite"]["files"]["build"]["files"]["early-bootstrap.js"];
    let data = &result[8 + word(&result, 4).unwrap()..];
    assert!(data.starts_with(BOOTSTRAP));
    assert!(data.ends_with(source));
    assert_eq!(node["size"], data.len());
    assert_eq!(node["integrity"]["hash"], digest(data));
}

#[test]
fn leaves_unmodified_file_bytes_intact_and_checks_required_entries() {
    let header = json!({"files": {
        ".vite":{"files":{"build":{"files":{"early-bootstrap.js":{"offset":"1","size":2}}}}},
        "z.bin":{"offset":"0","size":1}
    }});
    let raw = serialize(&header, b"Zjs").unwrap();
    assert!(patch(&raw, true).is_err());
    let result = patch(&raw, false).unwrap();
    let (header, start) = parse_header(&result).unwrap();
    assert_eq!(
        read_data(&result, start, &header["files"]["z.bin"]).unwrap(),
        b"Z"
    );
    assert!(patch(&raw[..raw.len() - 1], false).is_err());
}
