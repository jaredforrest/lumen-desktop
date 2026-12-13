//! ZIP extraction into a private sibling, published atomically without overwrite.
use crate::{JobResult, move_exact, uuid};
use std::ffi::{CStr, CString, OsStr};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

#[link(name = "archive")]
unsafe extern "C" {
    fn archive_read_new() -> *mut libc::c_void;
    fn archive_read_support_format_zip(a: *mut libc::c_void) -> libc::c_int;
    fn archive_read_open_fd(a: *mut libc::c_void, fd: libc::c_int, block: usize) -> libc::c_int;
    fn archive_read_next_header(a: *mut libc::c_void, e: *mut *mut libc::c_void) -> libc::c_int;
    fn archive_read_data(a: *mut libc::c_void, data: *mut libc::c_void, size: usize) -> isize;
    fn archive_read_free(a: *mut libc::c_void) -> libc::c_int;
    fn archive_error_string(a: *mut libc::c_void) -> *const libc::c_char;
    fn archive_entry_pathname(e: *mut libc::c_void) -> *const libc::c_char;
    fn archive_entry_filetype(e: *mut libc::c_void) -> libc::mode_t;
    fn archive_entry_symlink(e: *mut libc::c_void) -> *const libc::c_char;
    fn archive_entry_hardlink(e: *mut libc::c_void) -> *const libc::c_char;
}
struct Reader(*mut libc::c_void);
impl Drop for Reader {
    fn drop(&mut self) { unsafe { archive_read_free(self.0); } }
}
impl Reader {
    fn error(&self) -> String {
        let error=unsafe { archive_error_string(self.0) };
        if error.is_null() { "Cannot read this ZIP archive".into() }
        else { format!("Cannot extract ZIP: {}",unsafe { CStr::from_ptr(error) }.to_string_lossy()) }
    }
}
struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); }
}
fn safe_path(bytes: &[u8]) -> JobResult<PathBuf> {
    if bytes.contains(&b'\\') || bytes.contains(&b':') {return Err("ZIP contains an unsafe file name".into());}
    let path=Path::new(OsStr::from_bytes(bytes));
    if path.is_absolute() || path.components().any(|c|!matches!(c,Component::Normal(_)|Component::CurDir)) {
        return Err("ZIP contains a path outside its extraction folder".into());
    }
    Ok(path.components().filter_map(|c|if let Component::Normal(p)=c {Some(p)} else {None}).collect())
}
fn space_available(directory: &Path) -> JobResult<()> {
    let name=CString::new(directory.as_os_str().as_bytes()).map_err(|e|e.to_string())?;
    let mut stat=std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe {libc::statvfs(name.as_ptr(),stat.as_mut_ptr())}!=0 {return Err(std::io::Error::last_os_error().to_string());}
    let stat=unsafe {stat.assume_init()};
    if u128::from(stat.f_bavail)*u128::from(stat.f_frsize)<64*1024*1024 {
        return Err("Not enough free space to extract this ZIP; partial files were removed".into());
    }
    Ok(())
}
pub fn extract(source: &Path, mut progress: impl FnMut(&Path,usize)->JobResult<()>) -> JobResult<PathBuf> {
    if !source.extension().is_some_and(|s|s.eq_ignore_ascii_case("zip")) {return Err("Select a ZIP archive".into());}
    let input=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(source).map_err(|e|e.to_string())?;
    if !input.metadata().map_err(|e|e.to_string())?.is_file() {return Err("Select a regular ZIP file".into());}
    let parent=source.parent().ok_or("ZIP has no parent folder")?;
    let stage=Staging(parent.join(format!(".lumen-extract-{}",uuid()?)));
    fs::DirBuilder::new().mode(0o700).create(&stage.0).map_err(|e|e.to_string())?;
    let reader=Reader(unsafe {archive_read_new()});
    if reader.0.is_null() {return Err("Cannot initialise ZIP extraction".into());}
    if unsafe {archive_read_support_format_zip(reader.0)}!=0 || unsafe {archive_read_open_fd(reader.0,input.as_raw_fd(),65536)}!=0 {return Err(reader.error());}
    let mut entries=0;
    loop {
        progress(source,0)?;
        let mut entry=std::ptr::null_mut();
        let status=unsafe {archive_read_next_header(reader.0,&mut entry)};
        if status==1 {break;}
        if status!=0 {return Err(reader.error());}
        entries+=1;
        if entries>100_000 {return Err("ZIP contains more than 100,000 entries".into());}
        let name=unsafe {archive_entry_pathname(entry)};
        if name.is_null() {return Err("ZIP contains an unnamed entry".into());}
        let relative=safe_path(unsafe {CStr::from_ptr(name)}.to_bytes())?;
        let kind=unsafe {archive_entry_filetype(entry)};
        if unsafe {!archive_entry_symlink(entry).is_null() || !archive_entry_hardlink(entry).is_null()} || ![libc::S_IFREG,libc::S_IFDIR].contains(&kind) {
            return Err("ZIP contains links or special files; nothing was extracted".into());
        }
        if relative.as_os_str().is_empty() {
            if kind==libc::S_IFDIR {continue;}
            return Err("ZIP contains an empty file name".into());
        }
        let target=stage.0.join(&relative);
        progress(&relative,0)?;
        if kind==libc::S_IFDIR {fs::create_dir_all(&target).map_err(|e|e.to_string())?;continue;}
        fs::create_dir_all(target.parent().ok_or("Invalid ZIP folder")?).map_err(|e|e.to_string())?;
        let mut output=OpenOptions::new().write(true).create_new(true).mode(0o600).open(&target).map_err(|e|e.to_string())?;
        let mut buffer=[0u8;65536];
        loop {
            progress(&relative,0)?;
            let size=unsafe {archive_read_data(reader.0,buffer.as_mut_ptr().cast(),buffer.len())};
            if size<0 {return Err(reader.error());}
            if size==0 {break;}
            space_available(parent)?;
            output.write_all(&buffer[..size as usize]).map_err(|e|e.to_string())?;
            progress(&relative,size as usize)?;
        }
        output.sync_all().map_err(|e|e.to_string())?;
    }
    progress(source,0)?;
    let stem=source.file_stem().filter(|s|!s.is_empty()).unwrap_or(OsStr::new("Archive"));
    for number in 1..=10_000 {
        let mut name=stem.to_os_string();
        if number>1 {name.push(format!(" {number}"));}
        let target=parent.join(name);
        match move_exact(&stage.0,&target) {
            Ok(())=>{File::open(parent).and_then(|f|f.sync_all()).map_err(|e|e.to_string())?;return Ok(target);}
            Err(error) if error.kind()==std::io::ErrorKind::AlreadyExists=>continue,
            Err(error)=>return Err(error.to_string()),
        }
    }
    Err("Too many folders with this archive name already exist".into())
}
