use super::*;
pub fn writer(path: &Path) -> Result<Value> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let xml = read_xml(&mut archive, "word/document.xml")?;
    let document = Document::parse(&xml)?;
    let paragraphs = document
        .descendants()
        .filter(|part| is(*part, W, "p"))
        .map(|paragraph| {
            let runs = paragraph
                .descendants()
                .filter(|part| is(*part, W, "r"))
                .map(run_details)
                .collect::<Vec<_>>();
            json!({"text":texts(paragraph, W), "runs":runs})
        })
        .collect::<Vec<_>>();
    let sections = document
        .descendants()
        .filter(|part| is(*part, W, "sectPr"))
        .map(|section| {
            let mut values = Map::new();
            for item in section.children().filter(|item| item.is_element()) {
                if ["pgSz", "pgMar", "cols", "type"].contains(&local(item)) {
                    values.insert(local(item).to_owned(), attrs(item));
                }
            }
            Value::Object(values)
        })
        .collect::<Vec<_>>();
    let tables = document
        .descendants()
        .filter(|part| is(*part, W, "tbl"))
        .map(|table| {
            table
                .children()
                .filter(|row| is(*row, W, "tr"))
                .map(|row| {
                    row.children()
                        .filter(|cell| is(*cell, W, "tc"))
                        .map(|cell| texts(cell, W))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let changes = document.descendants().filter(|part| part.is_element() && ["ins", "del"].contains(&local(*part))).map(
        |change| {
        json!({"kind":local(change),"author":change.attribute((W,"author")).unwrap_or(""),"text":texts(change,W)})
    }).collect::<Vec<_>>();
    let stories = stories(&mut archive)?;
    let comments = comments(&mut archive)?;
    let links = links(&mut archive)?;
    Ok(
        json!({"paragraphs":paragraphs,"tables":tables,"sections":sections,"stories":stories,"comments":comments,
                "changes":changes,"links":links,"media":media(&mut archive,"word/media/")?}),
    )
}

fn run_details(run: Node<'_, '_>) -> Value {
    let mut format = Map::new();
    if let Some(properties) = child(run, W, "rPr") {
        for item in properties.children().filter(|item| item.is_element()) {
            format.insert(local(item).to_owned(), attrs(item));
        }
    }
    json!({"text":texts(run, W), "format":format})
}

fn stories(archive: &mut ZipArchive<File>) -> Result<Vec<Value>> {
    let mut stories = Vec::new();
    for name in names(archive) {
        if (name.starts_with("word/header") || name.starts_with("word/footer"))
            && name.ends_with(".xml")
        {
            let xml = read_xml(archive, &name)?;
            let doc = Document::parse(&xml)?;
            stories.push(json!({"kind":if name.starts_with("word/header"){"header"}
                        else{"footer"},"paragraphs":doc.descendants().filter(|part|is(*part,W,"p")).map(|p|texts(p,
                        W)).collect::<Vec<_>>()}));
        }
    }
    stories.sort_by_key(|item| {
        (
            item["kind"].as_str().unwrap_or("").to_owned(),
            item["paragraphs"].to_string(),
        )
    });
    Ok(stories)
}

fn comments(archive: &mut ZipArchive<File>) -> Result<Vec<Value>> {
    let mut comments = Vec::new();
    if has(archive, "word/comments.xml") {
        let xml = read_xml(archive, "word/comments.xml")?;
        let doc = Document::parse(&xml)?;
        comments = doc
            .descendants()
            .filter(|part| is(*part, W, "comment"))
            .map(|c| json!({"author":c.attribute((W,"author")).unwrap_or(""),"text":texts(c,W)}))
            .collect();
    }
    Ok(comments)
}

fn links(archive: &mut ZipArchive<File>) -> Result<Vec<String>> {
    let mut links = Vec::new();
    if has(archive, "word/_rels/document.xml.rels") {
        let xml = read_xml(archive, "word/_rels/document.xml.rels")?;
        let doc = Document::parse(&xml)?;
        links = doc
            .root_element()
            .children()
            .filter(|part| {
                part.is_element()
                    && part
                        .attribute("Type")
                        .is_some_and(|v| v.ends_with("/hyperlink"))
            })
            .filter_map(|part| attr(part, "Target"))
            .collect();
        links.sort();
    }
    Ok(links)
}
