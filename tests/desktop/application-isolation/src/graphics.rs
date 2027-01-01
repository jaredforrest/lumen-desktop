use super::*;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct DeviceIdentity {
    pub(super) dev: u64,
    pub(super) ino: u64,
    pub(super) rdev: u64,
}

pub(super) fn device_identity_matches(
    kind_is_character: bool,
    observed: DeviceIdentity,
    expected: DeviceIdentity,
) -> bool {
    kind_is_character && observed == expected
}

pub(super) fn sysfs_device_matches(expected: &str, dev: &str, uevent: &str) -> bool {
    dev.trim() == expected && uevent.lines().any(|line| line == "DEVNAME=udmabuf")
}

pub(super) fn software_device() -> Result<(File, DeviceIdentity)> {
    let path = Path::new("/dev/udmabuf");
    let info = fs::symlink_metadata(path)?;
    if !info.file_type().is_char_device() {
        return Err(malformed("Software allocator must be a character device"));
    }
    let cpath = CString::new("/dev/udmabuf")?;
    // SAFETY: The CString owns a live NUL-terminated device path throughout access.
    if unsafe { libc::access(cpath.as_ptr(), libc::R_OK | libc::W_OK) } != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let rdev = info.rdev();
    let major = ((rdev >> 8) & 0xfff) | ((rdev >> 32) & 0xfffff000);
    let minor = (rdev & 0xff) | ((rdev >> 12) & 0xffffff00);
    let expected = format!("{major}:{minor}");
    if !sysfs_device_matches(
        &expected,
        &fs::read_to_string("/sys/class/misc/udmabuf/dev")?,
        &fs::read_to_string("/sys/class/misc/udmabuf/uevent")?,
    ) {
        return Err(malformed(
            "Software allocator identity does not match sysfs",
        ));
    }
    // SAFETY: The pathname remains live. O_PATH without creation requires
    // no mode argument. The sandbox mounts this inherited fd via /proc/self/fd.
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_PATH | libc::O_NOFOLLOW) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: Successful open returned a new descriptor owned only here.
    let file = unsafe { File::from_raw_fd(fd) };
    let pinned = file.metadata()?;
    let identity = DeviceIdentity {
        dev: pinned.dev(),
        ino: pinned.ino(),
        rdev: pinned.rdev(),
    };
    if !device_identity_matches(
        pinned.file_type().is_char_device(),
        identity,
        DeviceIdentity {
            dev: info.dev(),
            ino: info.ino(),
            rdev,
        },
    ) {
        return Err(malformed("Software allocator changed before binding"));
    }
    Ok((file, identity))
}

pub(super) fn inside_graphics(mut args: impl Iterator<Item = OsString>) -> Result<()> {
    let number = |value: Option<OsString>| -> Result<u64> {
        Ok(value
            .ok_or("Missing device identity")?
            .to_string_lossy()
            .parse()?)
    };
    let expected = DeviceIdentity {
        dev: number(args.next())?,
        ino: number(args.next())?,
        rdev: number(args.next())?,
    };
    if args.next().as_deref() != Some(OsStr::new("--")) {
        return Err(malformed("Missing child command"));
    }
    let command = args.collect::<Vec<_>>();
    if command.is_empty() {
        return Err(malformed("Missing child command"));
    }
    let info = fs::symlink_metadata("/dev/udmabuf")?;
    if !device_identity_matches(
        info.file_type().is_char_device(),
        DeviceIdentity {
            dev: info.dev(),
            ino: info.ino(),
            rdev: info.rdev(),
        },
        expected,
    ) {
        return Err(malformed("Bound software allocator changed"));
    }
    Err(Command::new(&command[0]).args(&command[1..]).exec().into())
}
