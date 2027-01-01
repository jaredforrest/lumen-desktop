//! Descriptor ownership shared by both private protocol clients.
use std::{ffi::CStr, fs::File, io, os::fd::FromRawFd};

pub(super) fn memory_file(name: &CStr) -> io::Result<File> {
    // SAFETY: The borrowed C string remains terminated and live through the call.
    let fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: A successful memfd_create transfers a fresh descriptor exactly once.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(super) fn nonblocking_input() -> io::Result<()> {
    // SAFETY: F_GETFL reads the standard input status without a third argument.
    let flags = unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_GETFL) };
    // SAFETY: F_SETFL accepts the existing flags plus O_NONBLOCK as a C integer.
    if flags < 0 || unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn poll(pair: &mut [libc::pollfd; 2], timeout: i32) -> i32 {
    // SAFETY: The exclusive array reference guarantees two writable pollfd entries.
    unsafe { libc::poll(pair.as_mut_ptr(), 2, timeout) }
}
