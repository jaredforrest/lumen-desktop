use super::{DateTime, Local, MetadataExt, Path, Service, Utc, Value, fs, json};
fn identity(number: u32, group: bool) -> String {
    let mut buffer = vec![0_i8; 16_384];
    // SAFETY: libc writes only inside the supplied scratch buffer and result structure.
    unsafe {
        if group {
            let mut value: libc::group = std::mem::zeroed();
            let mut found = std::ptr::null_mut();
            if libc::getgrgid_r(
                number,
                &mut value,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut found,
            ) == 0
                && !found.is_null()
            {
                return std::ffi::CStr::from_ptr(value.gr_name)
                    .to_string_lossy()
                    .into_owned();
            }
        } else {
            let mut value: libc::passwd = std::mem::zeroed();
            let mut found = std::ptr::null_mut();
            if libc::getpwuid_r(
                number,
                &mut value,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut found,
            ) == 0
                && !found.is_null()
            {
                return std::ffi::CStr::from_ptr(value.pw_name)
                    .to_string_lossy()
                    .into_owned();
            }
        }
    }
    number.to_string()
}

fn kind(mode: u32) -> char {
    match mode & libc::S_IFMT {
        libc::S_IFDIR => 'd',
        libc::S_IFLNK => 'l',
        libc::S_IFCHR => 'c',
        libc::S_IFBLK => 'b',
        libc::S_IFIFO => 'p',
        libc::S_IFSOCK => 's',
        _ => '-',
    }
}
fn filemode(mode: u32) -> String {
    let kind = kind(mode);
    let mut text = String::from(kind);
    for (index, (bit, normal)) in [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ]
    .into_iter()
    .enumerate()
    {
        let mut letter = if mode & bit != 0 { normal } else { '-' };
        if index == 2 && mode & libc::S_ISUID != 0 {
            letter = if letter == 'x' { 's' } else { 'S' };
        }
        if index == 5 && mode & libc::S_ISGID != 0 {
            letter = if letter == 'x' { 's' } else { 'S' };
        }
        if index == 8 && mode & libc::S_ISVTX != 0 {
            letter = if letter == 'x' { 't' } else { 'T' };
        }
        text.push(letter);
    }
    text
}

impl Service {
    pub(super) fn info(&self, path: &Path) -> Result<Value, String> {
        let info = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
        let state = self
            .tags
            .lock()
            .unwrap()
            .tag(&json!({"action":"describe-link","path":path,"mode":info.mode()}))?;
        let date = DateTime::<Utc>::from_timestamp(info.mtime(), info.mtime_nsec() as u32)
            .ok_or("Invalid modification time")?
            .with_timezone(&Local)
            .format("%B %d, %Y at %H:%M:%S %Z")
            .to_string();
        let mime = mime_guess::from_path(path)
            .first_raw()
            .unwrap_or("Document");
        let kind = if state["link"] == true {
            "Symbolic link"
        } else if state["directory"] == true {
            "Folder"
        } else {
            mime
        };
        let target = if state["link"] == true {
            fs::read_link(path)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .to_string()
        } else {
            String::new()
        };
        Ok(
            json!({"info":{"name":path.file_name().unwrap_or_default().to_string_lossy().to_string(),
            "location":path.parent().unwrap_or(path),"kind":kind,"size":format!("{} bytes",info.len()),
            "modified":date,"permissions":filemode(info.mode()),"owner":identity(info.uid(),false),
            "group":identity(info.gid(),true),"target":target,"linkStatus":state["linkStatus"],
                "linkDetail":state["linkDetail"]}}),
        )
    }
}
