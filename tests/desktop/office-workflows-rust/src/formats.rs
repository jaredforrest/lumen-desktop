//! Independent package identity and structured OOXML facts.
use crate::Result;
use roxmltree::{Document, Node};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const S: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const DOC_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn is(node: Node<'_, '_>, namespace: &str, name: &str) -> bool {
    node.is_element()
        && node.tag_name().namespace() == Some(namespace)
        && node.tag_name().name() == name
}
fn local<'a, 'input>(node: Node<'a, 'input>) -> &'input str {
    node.tag_name().name()
}
fn child<'a, 'input>(
    node: Node<'a, 'input>,
    namespace: &str,
    name: &str,
) -> Option<Node<'a, 'input>> {
    node.children().find(|item| is(*item, namespace, name))
}
fn attr(node: Node<'_, '_>, name: &str) -> Option<String> {
    node.attribute(name).map(str::to_owned)
}
fn attrs(node: Node<'_, '_>) -> Value {
    let mut values = Map::new();
    for attribute in node.attributes() {
        values.insert(attribute.name().to_owned(), json!(attribute.value()));
    }
    Value::Object(values)
}
fn texts(node: Node<'_, '_>, namespace: &str) -> String {
    node.descendants()
        .filter(|part| is(*part, namespace, "t"))
        .filter_map(|part| part.text())
        .collect::<Vec<_>>()
        .join("")
}
fn read_zip(archive: &mut ZipArchive<File>, name: &str) -> Result<Vec<u8>> {
    let mut file = archive.by_name(name)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}
fn read_xml(archive: &mut ZipArchive<File>, name: &str) -> Result<String> {
    Ok(String::from_utf8(read_zip(archive, name)?)?)
}
fn names(archive: &ZipArchive<File>) -> Vec<String> {
    archive.file_names().map(str::to_owned).collect()
}
fn has(archive: &ZipArchive<File>, name: &str) -> bool {
    archive.file_names().any(|part| part == name)
}
pub fn digest(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}
pub fn package_kind(path: &Path) -> &'static str {
    let Ok(bytes) = fs::read(path) else {
        return "unknown";
    };
    if bytes.starts_with(b"%PDF-") {
        return "pdf";
    }
    let Ok(mut archive) = ZipArchive::new(std::io::Cursor::new(bytes)) else {
        return "unknown";
    };
    if let Ok(mut mime) = archive.by_name("mimetype") {
        let mut value = String::new();
        if mime.read_to_string(&mut value).is_err() {
            return "unknown-zip";
        }
        return match value.as_str() {
            "application/vnd.oasis.opendocument.text" => "odt",
            "application/vnd.oasis.opendocument.spreadsheet" => "ods",
            "application/vnd.oasis.opendocument.presentation" => "odp",
            "application/vnd.storyteller.deckcraft+zip" => "deck-native",
            _ => "unknown-zip",
        };
    }
    let present = |name: &str| archive.file_names().any(|part| part == name);
    if present("[Content_Types].xml") {
        for (part, kind) in [
            ("word/document.xml", "docx"),
            ("xl/workbook.xml", "xlsx"),
            ("ppt/presentation.xml", "pptx"),
        ] {
            if present(part) {
                return kind;
            }
        }
    }
    "unknown"
}
fn media(archive: &mut ZipArchive<File>, prefix: &str) -> Result<Vec<String>> {
    let mut result = Vec::new();
    for name in names(archive) {
        if name.starts_with(prefix) && !name.ends_with('/') {
            result.push(format!("{:x}", Sha256::digest(read_zip(archive, &name)?)));
        }
    }
    result.sort();
    Ok(result)
}
mod comparison;
mod slides;
mod word;
mod workbook;
pub use comparison::differences;
pub use slides::presentation;
pub use word::writer;
pub use workbook::spreadsheet;
fn normalise_relative(base: &str, target: &str) -> String {
    let mut parts = Vec::new();
    for part in format!("{base}/{target}").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            value => parts.push(value.to_owned()),
        }
    }
    parts.join("/")
}
#[cfg(test)]
mod tests;
