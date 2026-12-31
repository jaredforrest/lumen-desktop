use super::*;
use std::io::Write;
use zip::write::FileOptions;
fn archive(parts: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("sample.zip");
    let file = File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for (name, data) in parts {
        zip.start_file(*name, FileOptions::default()).unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    (root, path)
}
#[test]
fn container_identity_ignores_suffix() {
    let (_root, path) = archive(&[
        ("mimetype", "application/vnd.storyteller.deckcraft+zip"),
        ("presentation.json", "{}"),
    ]);
    assert_eq!(package_kind(&path), "deck-native");
    let (_root, path) = archive(&[("mimetype", "application/vnd.oasis.opendocument.text")]);
    assert_eq!(package_kind(&path), "odt");
}
#[test]
fn writer_keeps_header_footer_roles() {
    let doc = format!(
        "<w:document xmlns:w=\"{W}\"><w:body><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Title</w:t></w:r><w:ins \
            w:author=\"Fixture\"><w:r><w:t>New</w:t></w:r></w:ins></w:p><w:sectPr><w:pgSz \
            w:w=\"123\"/></w:sectPr></w:body></w:document>"
    );
    let header = format!("<w:hdr xmlns:w=\"{W}\"><w:p><w:r><w:t>Header</w:t></w:r></w:p></w:hdr>");
    let footer = header.replace("Header", "Footer");
    let (_root, path) = archive(&[
        ("[Content_Types].xml", "<Types/>"),
        ("word/document.xml", &doc),
        ("word/header1.xml", &header),
        ("word/footer1.xml", &footer),
    ]);
    let facts = writer(&path).unwrap();
    assert_eq!(facts["paragraphs"][0]["text"], "TitleNew");
    assert_eq!(facts["changes"][0]["author"], "Fixture");
    assert_eq!(facts["sections"][0]["pgSz"]["w"], "123");
    assert_eq!(
        facts["stories"],
        json!([{"kind":"footer","paragraphs":["Footer"]},{"kind":"header","paragraphs":["Header"]}])
    );
}
#[test]
fn spreadsheet_keeps_formula_error_and_format() {
    let workbook = format!(
        "<workbook xmlns=\"{S}\" xmlns:r=\"{DOC_R}\"><sheets><sheet name=\"Data\" r:id=\"r1\"/></sheets></workbook>"
    );
    let sheet = format!(
        "<worksheet xmlns=\"{S}\"><sheetData><row r=\"2\" hidden=\"1\"><c r=\"A2\" t=\"e\" \
            s=\"1\"><f>UNKNOWN()</f><v>#NAME?</v></c></row></sheetData><autoFilter ref=\"A1:A2\"/></worksheet>"
    );
    let styles = format!(
        "<styleSheet xmlns=\"{S}\"><numFmts><numFmt numFmtId=\"164\" formatCode=\"yyyy-mm-dd\"/></numFmts><cellXfs><xf \
            numFmtId=\"0\"/><xf numFmtId=\"164\"/></cellXfs></styleSheet>"
    );
    let (_root, path) = archive(&[
        ("[Content_Types].xml", "<Types/>"),
        ("xl/workbook.xml", &workbook),
        (
            "xl/_rels/workbook.xml.rels",
            "<Relationships><Relationship Id=\"r1\" Target=\"worksheets/sheet1.xml\"/></Relationships>",
        ),
        ("xl/worksheets/sheet1.xml", &sheet),
        ("xl/styles.xml", &styles),
    ]);
    let facts = spreadsheet(&path).unwrap();
    assert_eq!(
        facts["sheets"][0]["cells"]["A2"],
        json!({"value":"#NAME?","type":"e","formula":"UNKNOWN()","numberFormat":"yyyy-mm-dd"})
    );
    assert_eq!(facts["sheets"][0]["hiddenRows"], json!(["2"]));
    assert!(
        facts["sheets"][0]["filter"]
            .as_str()
            .unwrap()
            .contains("A1:A2")
    );
}
#[test]
fn typed_nested_differences() {
    let rows = differences(
        &json!({"comments":[{"text":"Review"}],"count":1}),
        &json!({"comments":[],"count":true}),
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["field"], "comments");
    assert_eq!(rows[0]["before"], json!([{"text":"Review"}]));
    assert_eq!(rows[1]["field"], "count");
}
