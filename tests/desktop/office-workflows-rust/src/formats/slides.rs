use super::*;
pub fn presentation(path: &Path) -> Result<Value> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let root_xml = read_xml(&mut archive, "ppt/presentation.xml")?;
    let root = Document::parse(&root_xml)?;
    let size = root
        .descendants()
        .find(|part| is(*part, P, "sldSz"))
        .map(attrs);
    let mut slide_names = names(&archive)
        .into_iter()
        .filter(|name| name.starts_with("ppt/slides/slide") && name.ends_with(".xml"))
        .collect::<Vec<_>>();
    slide_names.sort_by_key(|name| {
        name.rsplit('/')
            .next()
            .unwrap_or("")
            .trim_start_matches("slide")
            .trim_end_matches(".xml")
            .parse::<usize>()
            .unwrap_or(0)
    });
    let mut slides = Vec::new();
    for name in slide_names {
        let xml = read_xml(&mut archive, &name)?;
        let doc = Document::parse(&xml)?;
        let layout = layout(&mut archive, &name)?;
        let transitions=doc.descendants().filter(|part|is(*part,P,"transition")).map(
            |part|json!({"attributes":attrs(part),"effects":part.children().filter(|node|node.is_element()).map(
                    local).collect::<Vec<_>>()})).collect::<Vec<_>>();
        let geometry=doc.descendants().filter(|part|is(*part,A,"xfrm")).map(|part|json!({"attributes":attrs(part),
                    "children":part.children().filter(|node|node.is_element()).map(
                    |node|json!({"kind":local(node),"attributes":attrs(node)})).collect::<Vec<_>>()}))
            .collect::<Vec<_>>();
        slides.push(json!({"text":texts(doc.root_element(),A),"layout":layout,"transitions":transitions,
                    "geometry":geometry}));
    }
    let notes = notes(&mut archive)?;
    let fonts = fonts(&mut archive)?;
    Ok(
        json!({"slides":slides,"notes":notes,"size":size,"fonts":fonts,"media":media(&mut archive,"ppt/media/")?}),
    )
}

fn layout(archive: &mut ZipArchive<File>, name: &str) -> Result<Option<Value>> {
    let relation = format!(
        "ppt/slides/_rels/{}.rels",
        name.rsplit('/').next().ok_or("Slide name")?
    );
    let mut layout = None;
    if has(archive, &relation) {
        let relation_xml = read_xml(archive, &relation)?;
        let relation_doc = Document::parse(&relation_xml)?;
        if let Some(target) = relation_doc
            .root_element()
            .children()
            .find(|part| {
                part.is_element()
                    && part
                        .attribute("Type")
                        .is_some_and(|value| value.ends_with("/slideLayout"))
            })
            .and_then(|part| part.attribute("Target"))
        {
            let path = if target.starts_with('/') {
                target.trim_start_matches('/').to_owned()
            } else {
                normalise_relative("ppt/slides", target)
            };
            let layout_xml = read_xml(archive, &path)?;
            let layout_doc = Document::parse(&layout_xml)?;
            let element = layout_doc.root_element();
            let content = child(element, P, "cSld");
            layout = Some(
                json!({"type":element.attribute("type"),"name":content.and_then(|node|node.attribute("name"))}),
            );
        }
    }
    Ok(layout)
}

fn notes(archive: &mut ZipArchive<File>) -> Result<Vec<String>> {
    let mut note_names = names(archive)
        .into_iter()
        .filter(|name| name.starts_with("ppt/notesSlides/notesSlide") && name.ends_with(".xml"))
        .collect::<Vec<_>>();
    note_names.sort();
    let mut notes = Vec::new();
    for name in note_names {
        let xml = read_xml(archive, &name)?;
        notes.push(texts(Document::parse(&xml)?.root_element(), A));
    }
    Ok(notes)
}

fn fonts(archive: &mut ZipArchive<File>) -> Result<Vec<Value>> {
    let mut theme_names = names(archive)
        .into_iter()
        .filter(|name| name.starts_with("ppt/theme/theme") && name.ends_with(".xml"))
        .collect::<Vec<_>>();
    theme_names.sort();
    let mut fonts = Vec::new();
    for name in theme_names {
        let xml = read_xml(archive, &name)?;
        let doc = Document::parse(&xml)?;
        for parent in doc
            .descendants()
            .filter(|part| part.is_element() && ["majorFont", "minorFont"].contains(&local(*part)))
        {
            for child in parent
                .children()
                .filter(|part| part.is_element() && local(*part) == "latin")
            {
                fonts.push(json!({"role":local(parent),"typeface":child.attribute("typeface")}));
            }
        }
    }
    Ok(fonts)
}
