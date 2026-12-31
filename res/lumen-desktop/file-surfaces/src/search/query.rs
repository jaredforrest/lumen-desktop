use super::filters::Filters;
use super::{Index, Path, Result, SqlValue, Value, json, params_from_iter};
impl Index {
    pub fn search(&self, query: &str) -> Result<Value> {
        let query = query.chars().take(256).collect::<String>();
        let terms = shell_words::split(&query).map_err(|e| e.to_string())?;
        let filters = Filters::parse(&terms)?;
        if filters.words.is_empty() {
            return Ok(json!({"results":[],"more":false}));
        }
        let (sql, params) = filters.statement();
        self.results(sql, params)
    }
    fn results(&self, sql: String, params: Vec<SqlValue>) -> Result<Value> {
        let db = self.connect()?;
        let mut statement = db.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = statement
            .query_map(params_from_iter(params), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, f64>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut results = Vec::new();
        for row in rows {
            let (path, name, folder, size, mtime) = row.map_err(|e| e.to_string())?;
            let selected = match self.allowed(&path) {
                Ok(value) => value,
                Err(_) => continue,
            };
            let token = match self.token(&selected) {
                Ok(value) => value,
                Err(_) => continue,
            };
            let mime = if folder != 0 {
                "inode/directory"
            } else {
                mime_guess::from_path(&name)
                    .first_raw()
                    .unwrap_or("application/octet-stream")
            };
            let parent = Path::new(&path).parent().unwrap_or(Path::new("/"));
            results.push(json!({"kind":"file","id":path,"path":path,"token":token,"title":name,"subtitle":parent,
                        "folder":folder!=0,"size":size,"mtime":mtime,"mime":mime}));
        }
        let more = results.len() > 80;
        results.truncate(80);
        Ok(json!({"results":results,"more":more}))
    }
}
