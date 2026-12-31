use super::{AsRawFd, CStr, Component, File, JobResult, OsStr, OsStrExt, Path, PathBuf};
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
pub(super) struct Reader(*mut libc::c_void);
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe {
            archive_read_free(self.0);
        }
    }
}
impl Reader {
    fn error(&self) -> String {
        let error = unsafe { archive_error_string(self.0) };
        if error.is_null() {
            "Cannot read this ZIP archive".into()
        } else {
            format!(
                "Cannot extract ZIP: {}",
                unsafe { CStr::from_ptr(error) }.to_string_lossy()
            )
        }
    }
}
fn safe_path(bytes: &[u8]) -> JobResult<PathBuf> {
    if bytes.contains(&b'\\') || bytes.contains(&b':') {
        return Err("ZIP contains an unsafe file name".into());
    }
    let path = Path::new(OsStr::from_bytes(bytes));
    if path.is_absolute()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err("ZIP contains a path outside its extraction folder".into());
    }
    Ok(path
        .components()
        .filter_map(|c| {
            if let Component::Normal(p) = c {
                Some(p)
            } else {
                None
            }
        })
        .collect())
}
impl Reader {
    pub(super) fn open(input: &File) -> JobResult<Self> {
        let reader = Reader(unsafe { archive_read_new() });
        if reader.0.is_null() {
            return Err("Cannot initialise ZIP extraction".into());
        }
        if unsafe { archive_read_support_format_zip(reader.0) } != 0
            || unsafe { archive_read_open_fd(reader.0, input.as_raw_fd(), 65536) } != 0
        {
            return Err(reader.error());
        }
        Ok(reader)
    }
    pub(super) fn next_entry(
        &self,
        entries: &mut usize,
    ) -> JobResult<Option<(PathBuf, libc::mode_t)>> {
        let mut entry = std::ptr::null_mut();
        let status = unsafe { archive_read_next_header(self.0, &mut entry) };
        if status == 1 {
            return Ok(None);
        }
        if status != 0 {
            return Err(self.error());
        }
        *entries += 1;
        if *entries > 100_000 {
            return Err("ZIP contains more than 100,000 entries".into());
        }
        let name = unsafe { archive_entry_pathname(entry) };
        if name.is_null() {
            return Err("ZIP contains an unnamed entry".into());
        }
        let relative = safe_path(unsafe { CStr::from_ptr(name) }.to_bytes())?;
        let kind = unsafe { archive_entry_filetype(entry) };
        if unsafe {
            !archive_entry_symlink(entry).is_null() || !archive_entry_hardlink(entry).is_null()
        } || ![libc::S_IFREG, libc::S_IFDIR].contains(&kind)
        {
            return Err("ZIP contains links or special files; nothing was extracted".into());
        }
        Ok(Some((relative, kind)))
    }
    pub(super) fn read(&self, buffer: &mut [u8]) -> JobResult<usize> {
        let size = unsafe { archive_read_data(self.0, buffer.as_mut_ptr().cast(), buffer.len()) };
        if size < 0 {
            return Err(self.error());
        }
        Ok(size as usize)
    }
}
