use super::*;
pub fn spreadsheet(path: &Path) -> Result<Value> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let book_xml = read_xml(&mut archive, "xl/workbook.xml")?;
    let book = Document::parse(&book_xml)?;
    let shared = shared_strings(&mut archive)?;
    let formats = number_formats(&mut archive)?;
    let rels = relationships(&mut archive)?;
    let mut sheets = Vec::new();
    for sheet in book.descendants().filter(|part| is(*part, S, "sheet")) {
        let xml = sheet_xml(&mut archive, sheet, &rels)?;
        let doc = Document::parse(&xml)?;
        let cells = read_cells(&doc, &shared, &formats)?;
        let filter = auto_filter(&doc, &xml);
        let hidden_rows = doc
            .descendants()
            .filter(|part| is(*part, S, "row") && part.attribute("hidden") == Some("1"))
            .filter_map(|row| attr(row, "r"))
            .collect::<Vec<_>>();
        sheets.push(json!({"name":sheet.attribute("name"),"state":sheet.attribute("state").unwrap_or("visible"),
                    "cells":cells,"filter":filter,"hiddenRows":hidden_rows}));
    }
    let charts = charts(&mut archive)?;
    let names=book.descendants().filter(|part|is(*part,S,"definedName")).map(|part|json!({"name":part.attribute("name"),
                "sheet":part.attribute("localSheetId"),"value":part.text()})).collect::<Vec<_>>();
    Ok(json!({"sheets":sheets,"charts":charts,"names":names}))
}

fn shared_strings(archive: &mut ZipArchive<File>) -> Result<Vec<String>> {
    let shared = if has(archive, "xl/sharedStrings.xml") {
        let xml = read_xml(archive, "xl/sharedStrings.xml")?;
        let doc = Document::parse(&xml)?;
        doc.descendants()
            .filter(|part| is(*part, S, "si"))
            .map(|part| texts(part, S))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    Ok(shared)
}

fn number_formats(archive: &mut ZipArchive<File>) -> Result<Vec<String>> {
    let mut formats = Vec::new();
    if has(archive, "xl/styles.xml") {
        let xml = read_xml(archive, "xl/styles.xml")?;
        let doc = Document::parse(&xml)?;
        let custom = doc
            .descendants()
            .filter(|part| is(*part, S, "numFmt"))
            .filter_map(|part| Some((attr(part, "numFmtId")?, attr(part, "formatCode")?)))
            .collect::<BTreeMap<_, _>>();
        if let Some(xfs) = doc.descendants().find(|part| is(*part, S, "cellXfs")) {
            formats = xfs
                .children()
                .filter(|part| is(*part, S, "xf"))
                .map(|xf| {
                    let id = xf.attribute("numFmtId").unwrap_or("0");
                    custom
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| format!("builtin:{id}"))
                })
                .collect();
        }
    }
    Ok(formats)
}

fn charts(archive: &mut ZipArchive<File>) -> Result<Vec<Value>> {
    let mut charts = Vec::new();
    let mut chart_names = names(archive)
        .into_iter()
        .filter(|name| name.starts_with("xl/charts/chart") && name.ends_with(".xml"))
        .collect::<Vec<_>>();
    chart_names.sort();
    for name in chart_names {
        let xml = read_xml(archive, &name)?;
        let doc = Document::parse(&xml)?;
        charts.push(json!({"text":texts(doc.root_element(),A),
                    "references":doc.descendants().filter(|part|part.is_element()&&local(*part)=="f").filter_map(
                    |part|part.text()).collect::<Vec<_>>(),
                    "types":doc.descendants().filter(|part|part.is_element()&&local(*part).ends_with("Chart")).map(
                    local).collect::<Vec<_>>()}));
    }
    Ok(charts)
}

fn read_cells(
    doc: &Document<'_>,
    shared: &[String],
    formats: &[String],
) -> Result<Map<String, Value>> {
    let mut cells = Map::new();
    for cell in doc.descendants().filter(|part| is(*part, S, "c")) {
        let reference = cell.attribute("r").ok_or("Cell reference missing")?;
        let kind = cell.attribute("t").unwrap_or("n");
        let raw = child(cell, S, "v")
            .and_then(|node| node.text())
            .map(str::to_owned);
        let value = if kind == "s" {
            Some(
                shared
                    .get(
                        raw.as_deref()
                            .ok_or("Shared index missing")?
                            .parse::<usize>()?,
                    )
                    .ok_or("Shared index outside table")?
                    .clone(),
            )
        } else if kind == "inlineStr" {
            Some(texts(cell, S))
        } else {
            raw
        };
        let style = cell.attribute("s").unwrap_or("0").parse::<usize>()?;
        let number_format = if formats.is_empty() {
            "builtin:0".to_owned()
        } else {
            formats
                .get(style)
                .ok_or("Cell style outside table")?
                .clone()
        };
        cells.insert(reference.to_owned(),json!({"value":value,"type":kind,
                    "formula":child(cell,S,"f").and_then(|node|node.text()),"numberFormat":number_format}));
    }
    Ok(cells)
}

fn sheet_xml(
    archive: &mut ZipArchive<File>,
    sheet: Node<'_, '_>,
    rels: &BTreeMap<String, String>,
) -> Result<String> {
    let relation = sheet
        .attribute((DOC_R, "id"))
        .ok_or("Workbook sheet relation missing")?;
    let target = rels
        .get(relation)
        .ok_or("Workbook relation target missing")?;
    let name = if target.starts_with('/') {
        target.trim_start_matches('/').to_owned()
    } else {
        format!("xl/{target}")
    };
    read_xml(archive, &name)
}

fn auto_filter(doc: &Document<'_>, xml: &str) -> Option<String> {
    doc.descendants()
        .find(|part| is(*part, S, "autoFilter"))
        .map(|node| {
            if !node.children().any(|child| child.is_element()) {
                format!(
                    "<ns0:autoFilter xmlns:ns0=\"{S}\" ref=\"{}\" />",
                    node.attribute("ref").unwrap_or("")
                )
            } else {
                xml[node.range()].to_owned()
            }
        })
}

fn relationships(archive: &mut ZipArchive<File>) -> Result<BTreeMap<String, String>> {
    let rel_xml = read_xml(archive, "xl/_rels/workbook.xml.rels")?;
    let rel_doc = Document::parse(&rel_xml)?;
    let rels = rel_doc
        .root_element()
        .children()
        .filter(|part| part.is_element())
        .filter_map(|part| Some((attr(part, "Id")?, attr(part, "Target")?)))
        .collect::<BTreeMap<_, _>>();
    Ok(rels)
}
