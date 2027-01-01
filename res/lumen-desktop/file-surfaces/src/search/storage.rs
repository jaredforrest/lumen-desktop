use super::{
    Arc, AtomicBool, Connection, Duration, HashSet, Index, IndexRow, LineService, Mutex, Path,
    PathBuf, PermissionsExt, Result, Sender, Status, Value, env, fs, json, params,
};
impl Index {
    fn set_scope(conn: &Connection, roots: &[PathBuf]) -> Result<()> {
        let scope = serde_json::to_string(
            &roots
                .iter()
                .map(|root| root.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
        )
        .map_err(|e| e.to_string())?;
        let old: Option<String> = conn
            .query_row("SELECT value FROM settings WHERE key='scope'", [], |row| {
                row.get(0)
            })
            .ok();
        if old.as_deref() != Some(scope.as_str()) {
            conn.execute("DELETE FROM files", [])
                .map_err(|e| e.to_string())?;
            conn.execute(
                "INSERT OR REPLACE INTO settings VALUES ('scope', ?)",
                params![scope],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    pub fn new(
        roots: Vec<PathBuf>,
        database: PathBuf,
        changes: Sender<PathBuf>,
        emit: Arc<dyn Fn(Value) + Send + Sync>,
    ) -> Result<Self> {
        let (_connection, count) = Self::initialize(&database, &roots)?;
        let observer_changes = changes.clone();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event {
                for path in event.paths {
                    let directory = if path.is_dir() {
                        path
                    } else {
                        path.parent().unwrap_or(Path::new("/")).to_path_buf()
                    };
                    let _ = observer_changes.send(directory);
                }
            }
        })
        .map_err(|e| e.to_string())?;
        let mut random = [0_u8; 16];
        getrandom::fill(&mut random).map_err(|e| e.to_string())?;
        Ok(Self {
            roots,
            database,
            status: Mutex::new(Status {
                count,
                ..Status::default()
            }),
            scanning: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            watched: Mutex::new(HashSet::new()),
            watcher: Mutex::new(watcher),
            changes,
            emit,
            tags: Mutex::new(LineService::new(
                env::var("LUMEN_FILE_TAGS_BIN").unwrap_or_else(|_| "lumen-file-tags".into()),
            )),
            source_generation: hex::encode(random),
        })
    }
    fn initialize(database: &Path, roots: &[PathBuf]) -> Result<(Connection, usize)> {
        let parent = database.parent().ok_or("Invalid search cache path")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
        let conn = Connection::open(&database).map_err(|e| e.to_string())?;
        conn.busy_timeout(Duration::from_secs(3))
            .map_err(|e| e.to_string())?;
        conn.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY, name \
            TEXT, norm TEXT, basename TEXT, folder INTEGER, size INTEGER, mtime REAL, generation INTEGER); CREATE \
            TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT);").map_err(|e|e.to_string())?;
        let mut columns = conn
            .prepare("PRAGMA table_info(files)")
            .map_err(|e| e.to_string())?;
        let names = columns
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| e.to_string())?
            .filter_map(|row| row.ok())
            .collect::<HashSet<_>>();
        if !names.contains("tags") {
            conn.execute(
                "ALTER TABLE files ADD COLUMN tags TEXT NOT NULL DEFAULT ''",
                [],
            )
            .map_err(|e| e.to_string())?;
        }
        drop(columns);
        Self::set_scope(&conn, roots)?;
        let count = conn
            .query_row("SELECT count(*) FROM files", [], |row| {
                row.get::<_, usize>(0)
            })
            .map_err(|e| e.to_string())?;
        fs::set_permissions(&database, fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        Ok((conn, count))
    }
    pub(super) fn connect(&self) -> Result<Connection> {
        let conn = Connection::open(&self.database).map_err(|e| e.to_string())?;
        conn.busy_timeout(Duration::from_secs(3))
            .map_err(|e| e.to_string())?;
        Ok(conn)
    }
    pub(super) fn tag_text(&self, path: &str) -> Result<String> {
        let value = self
            .tags
            .lock()
            .map_err(|_| "File tags are unavailable")?
            .tag(&json!({"action":"index","path":path}))?;
        Ok(value["text"].as_str().unwrap_or("").to_owned())
    }
    pub(super) fn write_batch(conn: &mut Connection, batch: &mut Vec<IndexRow>) -> Result<()> {
        let transaction = conn.transaction().map_err(|e| e.to_string())?;
        for (path, name, norm, basename, folder, size, mtime, generation, tags) in batch.drain(..) {
            transaction
                .execute(
                    "INSERT OR REPLACE INTO files VALUES (?,?,?,?,?,?,?,?,?)",
                    params![
                        path, name, norm, basename, folder, size, mtime, generation, tags
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        transaction.commit().map_err(|e| e.to_string())
    }
}
