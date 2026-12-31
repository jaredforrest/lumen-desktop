use super::*;
pub(super) fn validate(cases: &Value) -> Result<&[Value]> {
    let rows = cases
        .as_array()
        .ok_or_else(|| fail("Font cases must be an array"))?;
    if !(1..=64).contains(&rows.len()) {
        return Err(fail("Bounded font cases required"));
    }
    let mut names = HashSet::new();
    for row in rows {
        validate_fields(row)?;
        if !names.insert(row["name"].as_str().unwrap()) {
            return Err(fail("Unique font case names required"));
        }
        let families = row["expectedFamilies"]
            .as_array()
            .ok_or_else(|| fail("Expected families required"))?;
        if !(1..=8).contains(&families.len())
            || families
                .iter()
                .any(|value| value.as_str().is_none_or(|s| s.is_empty() || s.len() > 256))
        {
            return Err(fail("Explicit expected font families required"));
        }
        let glyphs = row["expectedGlyphCount"]
            .as_u64()
            .ok_or_else(|| fail("Expected glyph count required"))?;
        if !(1..=4096).contains(&glyphs) {
            return Err(fail("Bounded glyph count required"));
        }
    }
    Ok(rows)
}

fn validate_fields(row: &Value) -> Result<()> {
    let object = row
        .as_object()
        .ok_or_else(|| fail("Font case must be an object"))?;
    if object.len() != 5
        || ![
            "name",
            "family",
            "text",
            "expectedFamilies",
            "expectedGlyphCount",
        ]
        .iter()
        .all(|key| object.contains_key(*key))
    {
        return Err(fail("Explicit font case fields required"));
    }
    for key in ["name", "family", "text"] {
        let text = row[key]
            .as_str()
            .ok_or_else(|| fail("Font case text required"))?;
        if text.is_empty() || text.len() > 1024 {
            return Err(fail("Bounded font case text required"));
        }
    }
    Ok(())
}
fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(super) fn page(rows: &[Value]) -> String {
    let mut page = String::from(
        "<html><head><meta charset=\"utf-8\"><title>Font policy fixture</title></head><body \
            style=\"background:#202124;color:#fff\">",
    );
    for (index, row) in rows.iter().enumerate() {
        page.push_str(&format!(
            "<div id=\"case-{index}\" style=\"font-size:32px;font-family:{}\">{}</div>",
            escape_html(row["family"].as_str().unwrap()),
            escape_html(row["text"].as_str().unwrap())
        ));
    }
    page.push_str("</body></html>");
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_implicit_font_expectations() {
        assert!(validate(&json!([])).is_err());
        assert!(validate(&json!([{"name":"x","family":"sans","text":"Hi","expectedFamilies":[],
                    "expectedGlyphCount":2}])).is_err());
        assert!(validate(&json!([{"name":"x","family":"sans","text":"Hi","expectedFamilies":["Some Font"],
                    "expectedGlyphCount":2}])).is_ok());
    }
    #[test]
    fn escapes_generated_html() {
        assert!(page(&[json!({"family":"A\"<","text":"<&"})]).contains("A&quot;&lt;"));
    }
}
