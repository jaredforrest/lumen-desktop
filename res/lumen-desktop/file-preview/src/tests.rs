use super::*;
#[test]
fn text_folder_and_document_previews() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("example.txt");
    fs::write(&file, "Plain text\n<b>literal</b>").unwrap();
    let text = preview(file.to_str().unwrap(), 1, 1400).unwrap();
    assert_eq!(text["type"], "text");
    assert_eq!(text["text"], "Plain text\n<b>literal</b>");
    assert_eq!(
        preview(root.path().to_str().unwrap(), 1, 1400).unwrap()["type"],
        "folder"
    );
    let document = root.path().join("document.docx");
    let file = File::create(&document).unwrap();
    let mut archive = zip::ZipWriter::new(file);
    use std::io::Write;
    archive
        .start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    archive
        .write_all(b"<document><p><t>Office text</t></p></document>")
        .unwrap();
    archive.finish().unwrap();
    assert_eq!(
        preview(document.to_str().unwrap(), 1, 1400).unwrap()["text"],
        "Office text"
    );
}
#[test]
fn binary_and_invalid_utf8_stay_generic() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("sample.bin");
    fs::write(&file, b"hello\0world").unwrap();
    assert_eq!(
        preview(file.to_str().unwrap(), 1, 1400).unwrap()["type"],
        "generic"
    );
}
#[test]
fn bounded_helper_expires_without_blocking_preview() {
    let started = std::time::Instant::now();
    assert!(limited(&["sh", "-c", "exec sleep 60"]).is_err());
    assert!(started.elapsed().as_secs() <= 10);
}
