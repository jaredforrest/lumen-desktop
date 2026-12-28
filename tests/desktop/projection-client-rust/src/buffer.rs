use super::*;

pub(super) fn allocate(state: &mut State, qh: &QueueHandle<State>) -> Result<File> {
    let fd =
        unsafe { libc::memfd_create(c"lumen-projection-protocol".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let mut file = unsafe { File::from_raw_fd(fd) };
    let size = 640 * 480 * 4;
    file.set_len(size)?;
    let mut pixels = vec![0_u8; size as usize];
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.copy_from_slice(&0xff8b4a4a_u32.to_ne_bytes());
    }
    file.write_all(&pixels)?;
    let pool = state
        .shm
        .as_ref()
        .ok_or("shm")?
        .create_pool(file.as_fd(), size as i32, qh, ());
    state.buffer = Some(pool.create_buffer(0, 640, 480, 640 * 4, wl_shm::Format::Argb8888, qh, ()));
    pool.destroy();
    Ok(file)
}
