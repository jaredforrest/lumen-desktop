//! Map inherited diagnostic pipes to descriptors 3 and 4 before exec.
use std::collections::BTreeSet;
use std::env;
use std::ffi::{CString, OsString};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::raw::{c_char, c_int};
use std::os::unix::ffi::OsStrExt;

const F_DUPFD_CLOEXEC: c_int = 1030;

unsafe extern "C" {
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    fn dup2(source: c_int, target: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn execv(path: *const c_char, arguments: *const *const c_char) -> c_int;
}

fn checked_fd(value: Option<OsString>, description: &str) -> Result<c_int, String> {
    let value = value.ok_or_else(|| format!("Missing {description} descriptor"))?;
    let text = value.to_str().ok_or_else(|| format!("Invalid {description} descriptor"))?;
    let fd = text.parse::<c_int>().map_err(|_| format!("Invalid {description} descriptor"))?;
    if fd < 0 {
        return Err(format!("Invalid {description} descriptor"));
    }
    Ok(fd)
}

fn duplicate_pipe(source: c_int) -> Result<OwnedFd, String> {
    // SAFETY: F_DUPFD_CLOEXEC takes a minimum descriptor as an int. Invalid inputs return an error.
    let duplicate = unsafe { fcntl(source, F_DUPFD_CLOEXEC, 10 as c_int) };
    if duplicate < 0 {
        return Err(format!("Cannot duplicate descriptor: {}", io::Error::last_os_error()));
    }
    // SAFETY: The kernel returned a new descriptor owned only by this guard.
    Ok(unsafe { OwnedFd::from_raw_fd(duplicate) })
}

fn run() -> Result<(), String> {
    let mut arguments = env::args_os().skip(1);
    let incoming = checked_fd(arguments.next(), "input")?;
    let outgoing = checked_fd(arguments.next(), "output")?;
    let command = arguments.collect::<Vec<_>>();
    if command.is_empty() {
        return Err("Missing explicit application command".into());
    }
    let command = command.iter().map(|value| CString::new(value.as_bytes()).map_err(
            |_| "NUL in application command".to_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    let input = duplicate_pipe(incoming)?;
    // A newly allocated descriptor cannot also be an inherited output pipe.
    if input.as_raw_fd() == outgoing {
        return Err("Invalid output descriptor".into());
    }
    let copied = [input, duplicate_pipe(outgoing)?];
    for (source, target) in copied.iter().zip([3, 4]) {
        // SAFETY: Owned duplicates start at 10, disjoint from both reserved diagnostic slots.
        if unsafe { dup2(source.as_raw_fd(), target) } < 0 {
            return Err(format!("Cannot map diagnostic pipe: {}", io::Error::last_os_error()));
        }
    }
    for fd in BTreeSet::from([incoming, outgoing]) {
        if fd != 3 && fd != 4 {
            // SAFETY: This launcher takes ownership of these inherited pipes and closes each once.
            unsafe { close(fd) };
        }
    }
    drop(copied);
    let mut pointers = command.iter().map(|value| value.as_ptr()).collect::<Vec<_>>();
    pointers.push(std::ptr::null());
    // SAFETY: All argument strings stay alive and the pointer array has a final null entry.
    unsafe { execv(command[0].as_ptr(), pointers.as_ptr()) };
    Err(format!("Cannot start application: {}", io::Error::last_os_error()))
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
