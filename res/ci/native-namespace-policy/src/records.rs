use super::{File, OpenOptions, OpenOptionsExt, Path, Value, Write, fs, io};
pub fn save_record_with<F>(out: &Path, record: &Value, publish: F) -> Result<(), String>
where
    F: FnOnce(&Path, &Path) -> io::Result<()>,
{
    let id =
        fs::read_to_string("/proc/sys/kernel/random/uuid").map_err(|error| error.to_string())?;
    let temporary = out.join(format!("record-{}", id.trim()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        serde_json::to_writer_pretty(&mut file, record).map_err(|error| error.to_string())?;
        file.write_all(b"\n").map_err(|error| error.to_string())?;
        file.flush().map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        publish(&temporary, &out.join("result.json")).map_err(|error| error.to_string())?;
        File::open(out)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| error.to_string())
    })();
    if temporary.exists() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub(super) fn save_record(out: &Path, record: &Value) -> Result<(), String> {
    save_record_with(out, record, |from, to| fs::rename(from, to))
}
