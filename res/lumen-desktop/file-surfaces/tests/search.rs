mod support;
use serde_json::{Value, json};
use std::io::Write;
use std::process::Command;
use std::time::Duration;
fn await_index(receiver: &std::sync::mpsc::Receiver<Value>) -> String {
    let mut indexed = false;
    let mut preview_generation = String::new();
    for _ in 0..20 {
        let message = receiver.recv_timeout(Duration::from_secs(2)).unwrap();
        if message["event"] == "ready" {
            preview_generation = message["previewGeneration"].as_str().unwrap().to_owned();
        }
        if message["event"] == "index" && message["count"] == 1 && message["scanning"] == false {
            indexed = true;
            break;
        }
    }
    assert!(indexed);
    preview_generation
}
#[test]
fn wip_search_scopes_results_and_rejects_stale_selections() {
    let root = tempfile::tempdir().unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let folder = root.path().join("scope");
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("report.txt");
    std::fs::write(&file, "private fixture").unwrap();
    let cache = root.path().join("cache");
    let file_tags = std::env::var("LUMEN_TEST_FILE_TAGS").ok();
    let file_preview = std::env::var("LUMEN_TEST_FILE_PREVIEW").ok();
    let support::Provider {
        mut child,
        mut input,
        receiver,
        reader,
    } = support::start(
        Command::new(env!("CARGO_BIN_EXE_lumen-search-rust-wip"))
            .env("LUMEN_SEARCH_ROOTS", json!([folder]).to_string())
            .env("XDG_RUNTIME_DIR", root.path())
            .env("LUMEN_FILE_TAGS_BIN", file_tags.as_deref().unwrap_or("cat"))
            .env(
                "LUMEN_FILE_PREVIEW_BIN",
                file_preview.as_deref().unwrap_or("lumen-file-preview"),
            )
            .env("XDG_CACHE_HOME", cache),
    );
    let preview_generation = await_index(&receiver);
    writeln!(
        input,
        "{}",
        json!({"id":1,"action":"search","query":"report"})
    )
    .unwrap();
    let response = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(response["id"], 1, "{response}");
    let token = response["results"][0]["token"].as_str().unwrap();
    assert!(token.len() > 64);
    check_browse(&mut input, &receiver, &folder, &file, token);
    if file_tags.is_some() && file_preview.is_some() {
        assert_eq!(preview_generation.len(), 48);
        writeln!(input, "{}", json!({"id":4,"action":"preview","path":file,"token":token,
                    "previewGeneration":preview_generation})).unwrap();
        let rendered = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(rendered["id"], 4, "{rendered}");
        assert_eq!(rendered["text"], "private fixture", "{rendered}");
        let snapshot = std::path::PathBuf::from(rendered["resourcePath"].as_str().unwrap());
        assert!(snapshot.exists());
        writeln!(input,"{}",json!({"id":5,"action":"retire-preview","requests":[4],
                    "previewGeneration":preview_generation})).unwrap();
        let retired = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(retired["retired"], true, "{retired}");
        assert!(!snapshot.exists());
    }
    drop(input);
    assert!(child.wait().unwrap().success());
    reader.join().unwrap();
}
fn check_browse(
    input: &mut std::process::ChildStdin,
    receiver: &std::sync::mpsc::Receiver<Value>,
    folder: &std::path::Path,
    file: &std::path::Path,
    token: &str,
) {
    writeln!(
        input,
        "{}",
        json!({"id":2,"action":"browse","path":file,"token":token,"parent":true})
    )
    .unwrap();
    let browse = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(browse["browse"], json!(folder));
    writeln!(
        input,
        "{}",
        json!({"id":3,"action":"browse","path":file,"token":"stale","parent":true})
    )
    .unwrap();
    let stale = receiver.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(stale["error"].as_str().is_some());
}
