use super::{Local, NaiveDate, Result, SqlValue, TimeZone, normalize};
fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
fn dates(terms: &[String]) -> Result<Vec<(&'static str, f64)>> {
    let mut bounds = Vec::new();
    for key in ["since", "before"] {
        let prefix = format!("{key}:");
        if let Some(value) = terms.iter().find_map(|term| term.strip_prefix(&prefix)) {
            if !value.is_empty() {
                let date = NaiveDate::parse_from_str(value, "%Y-%m-%d")
                    .map_err(|_| format!("{key} requires YYYY-MM-DD"))?;
                let midnight = date.and_hms_opt(0, 0, 0).ok_or("Invalid date")?;
                let local = Local
                    .from_local_datetime(&midnight)
                    .earliest()
                    .ok_or("Invalid local date")?;
                bounds.push((key, local.timestamp() as f64));
            }
        }
    }
    Ok(bounds)
}
fn words(terms: &[String]) -> Vec<String> {
    normalize(
        &terms
            .iter()
            .filter(|term| {
                !["kind:", "ext:", "in:", "since:", "before:", "tag:"]
                    .iter()
                    .any(|prefix| term.starts_with(prefix))
            })
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" "),
    )
    .split_whitespace()
    .take(8)
    .map(str::to_owned)
    .collect::<Vec<_>>()
}
pub(super) struct Filters<'a> {
    kind: String,
    extension: String,
    folder: &'a str,
    tags: Vec<String>,
    bounds: Vec<(&'static str, f64)>,
    pub(super) words: Vec<String>,
}
impl<'a> Filters<'a> {
    pub(super) fn parse(terms: &'a [String]) -> Result<Self> {
        let kind = terms
            .iter()
            .find_map(|term| term.strip_prefix("kind:"))
            .unwrap_or("")
            .to_lowercase();
        let extension = terms
            .iter()
            .find_map(|term| term.strip_prefix("ext:"))
            .unwrap_or("")
            .trim_start_matches('.')
            .to_lowercase();
        let folder = terms
            .iter()
            .find_map(|term| term.strip_prefix("in:"))
            .unwrap_or("");
        let tags = terms
            .iter()
            .filter_map(|term| term.strip_prefix("tag:"))
            .map(str::to_lowercase)
            .collect::<Vec<_>>();
        if tags.iter().any(|tag| {
            !["red", "orange", "yellow", "green", "blue", "purple", "grey"].contains(&tag.as_str())
        }) {
            return Err("Unknown colour tag".into());
        }
        let mut words = words(terms);
        let bounds = dates(terms)?;
        if (!kind.is_empty()
            || !extension.is_empty()
            || !folder.is_empty()
            || !bounds.is_empty()
            || !tags.is_empty())
            && words.is_empty()
        {
            words.push(String::new());
        }
        Ok(Self {
            kind,
            extension,
            folder,
            tags,
            bounds,
            words,
        })
    }
    pub(super) fn statement(self) -> (String, Vec<SqlValue>) {
        let Self {
            kind,
            extension,
            folder,
            tags,
            bounds,
            words,
        } = self;
        let mut sql = format!(
            "SELECT path,name,folder,size,mtime FROM files WHERE {}",
            vec!["norm LIKE ? ESCAPE '\\'"; words.len()].join(" AND ")
        );
        let mut params = words
            .iter()
            .map(|word| SqlValue::Text(format!("%{}%", escape_like(word))))
            .collect::<Vec<_>>();
        if kind == "folder" {
            sql.push_str(" AND folder=1");
        } else if kind == "file" {
            sql.push_str(" AND folder=0");
        }
        if !extension.is_empty() {
            sql.push_str(" AND lower(name) LIKE ? ESCAPE '\\'");
            params.push(SqlValue::Text(format!("%.{}", escape_like(&extension))));
        }
        if !folder.is_empty() {
            sql.push_str(" AND substr(norm,1,length(norm)-length(basename)) LIKE ? ESCAPE '\\'");
            params.push(SqlValue::Text(format!(
                "%{}%",
                escape_like(&normalize(folder))
            )));
        }
        for tag in &tags {
            sql.push_str(" AND instr(tags,?)>0");
            params.push(SqlValue::Text(format!("|{tag}|")));
        }
        for (key, value) in bounds {
            sql.push_str(if key == "since" {
                " AND mtime>=?"
            } else {
                " AND mtime<?"
            });
            params.push(SqlValue::Real(value));
        }
        sql.push_str(" ORDER BY CASE WHEN basename=? THEN 0 WHEN substr(basename,1,?)=? THEN 1 ELSE 2 END, folder \
            DESC, length(name), basename, path LIMIT 121");
        let words = words.join(" ").trim().to_owned();
        params.extend([
            SqlValue::Text(words.clone()),
            SqlValue::Integer(words.len() as i64),
            SqlValue::Text(words),
        ]);
        (sql, params)
    }
}
