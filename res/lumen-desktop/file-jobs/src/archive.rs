//! ZIP extraction into a private sibling, published atomically without overwrite.
use crate::{JobResult, move_exact, uuid};
use std::ffi::{CStr, CString, OsStr};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

mod reader;
use reader::Reader;
struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn space_available(directory: &Path) -> JobResult<()> {
    let name = CString::new(directory.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: name is terminated and stat reserves one aligned statvfs output.
    if unsafe { libc::statvfs(name.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: Successful statvfs initialized the output structure.
    let stat = unsafe { stat.assume_init() };
    if u128::from(stat.f_bavail) * u128::from(stat.f_frsize) < 64 * 1024 * 1024 {
        return Err("Not enough free space to extract this ZIP; partial files were removed".into());
    }
    Ok(())
}
fn open_source(source: &Path) -> JobResult<File> {
    if !source
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
    {
        return Err("Select a ZIP archive".into());
    }
    let input = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(source)
        .map_err(|e| e.to_string())?;
    if !input.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Select a regular ZIP file".into());
    }
    Ok(input)
}
pub fn extract(
    source: &Path,
    mut progress: impl FnMut(&Path, usize) -> JobResult<()>,
) -> JobResult<PathBuf> {
    let input = open_source(source)?;
    let parent = source.parent().ok_or("ZIP has no parent folder")?;
    let stage = Staging(parent.join(format!(".lumen-extract-{}", uuid()?)));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&stage.0)
        .map_err(|e| e.to_string())?;
    let reader = Reader::open(input)?;
    let mut entries = 0;
    loop {
        progress(source, 0)?;
        let Some((relative, kind)) = reader.next_entry(&mut entries)? else {
            break;
        };
        if relative.as_os_str().is_empty() {
            if kind == libc::S_IFDIR {
                continue;
            }
            return Err("ZIP contains an empty file name".into());
        }
        let target = stage.0.join(&relative);
        progress(&relative, 0)?;
        if kind == libc::S_IFDIR {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        extract_file(&reader, &target, &relative, parent, &mut progress)?;
    }
    progress(source, 0)?;
    publish(source, parent, &stage)
}
fn extract_file(
    reader: &Reader,
    target: &Path,
    relative: &Path,
    parent: &Path,
    progress: &mut impl FnMut(&Path, usize) -> JobResult<()>,
) -> JobResult<()> {
    fs::create_dir_all(target.parent().ok_or("Invalid ZIP folder")?).map_err(|e| e.to_string())?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(target)
        .map_err(|e| e.to_string())?;
    let mut buffer = [0u8; 65536];
    loop {
        progress(relative, 0)?;
        let size = reader.read(&mut buffer)?;
        if size == 0 {
            break;
        }
        space_available(parent)?;
        output
            .write_all(&buffer[..size])
            .map_err(|e| e.to_string())?;
        progress(relative, size)?;
    }
    output.sync_all().map_err(|e| e.to_string())?;
    Ok(())
}
fn publish(source: &Path, parent: &Path, stage: &Staging) -> JobResult<PathBuf> {
    let stem = source
        .file_stem()
        .filter(|s| !s.is_empty())
        .unwrap_or(OsStr::new("Archive"));
    for number in 1..=10_000 {
        let mut name = stem.to_os_string();
        if number > 1 {
            name.push(format!(" {number}"));
        }
        let target = parent.join(name);
        match move_exact(&stage.0, &target) {
            Ok(()) => {
                File::open(parent)
                    .and_then(|f| f.sync_all())
                    .map_err(|e| e.to_string())?;
                return Ok(target);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("Too many folders with this archive name already exist".into())
}
