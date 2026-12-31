use super::{
    CStr, Duration, FetchError, GSList, Instant, JoinHandle, Sender, c_char, c_void,
    e_client_util_free_object_slist, g_cancellable_cancel, g_cancellable_new, g_free,
    g_object_unref, mpsc, thread,
};
pub(super) struct Object(pub(super) *mut c_void);
impl Drop for Object {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Every Object wraps a full GObject reference from a constructor.
            unsafe { g_object_unref(self.0) };
        }
    }
}

pub(super) struct ObjectList(pub(super) *mut GSList);
impl Drop for ObjectList {
    fn drop(&mut self) {
        // SAFETY: EDS returns full references for each object in these lists.
        unsafe { e_client_util_free_object_slist(self.0) };
    }
}

pub(super) struct TimedCall {
    cancellable: Object,
    done: Sender<()>,
    timer: Option<JoinHandle<()>>,
}
impl TimedCall {
    pub(super) fn new() -> Self {
        Self::with_timeout(Duration::from_secs(12))
    }
    pub(super) fn bounded(deadline: Option<Instant>) -> Result<Self, FetchError> {
        let limit = Duration::from_secs(12);
        let remaining = deadline.map_or(limit, |end| end.saturating_duration_since(Instant::now()));
        if remaining.is_zero() {
            return Err(FetchError::Temporary);
        }
        Ok(Self::with_timeout(remaining.min(limit)))
    }
    fn with_timeout(timeout: Duration) -> Self {
        // SAFETY: GCancellable is a GObject with a full returned reference.
        let cancellable = Object(unsafe { g_cancellable_new() });
        let address = cancellable.0 as usize;
        let (done, receiver) = mpsc::channel();
        let timer = thread::spawn(move || {
            if receiver.recv_timeout(timeout).is_err() {
                // SAFETY: TimedCall keeps this GCancellable referenced until join.
                unsafe { g_cancellable_cancel(address as *mut c_void) };
            }
        });
        Self {
            cancellable,
            done,
            timer: Some(timer),
        }
    }
    pub(super) fn ptr(&self) -> *mut c_void {
        self.cancellable.0
    }
}
impl Drop for TimedCall {
    fn drop(&mut self) {
        let _ = self.done.send(());
        if let Some(timer) = self.timer.take() {
            let _ = timer.join();
        }
    }
}

pub(super) unsafe fn string(value: *const c_char) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: Native getter results are NUL-terminated and remain owned by
    // their live source/account object during this conversion.
    unsafe { CStr::from_ptr(value).to_string_lossy().into_owned() }
}

pub(super) unsafe fn owned_string(value: *mut c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    // SAFETY: EDS/libical returns a newly allocated NUL-terminated string.
    let copy = unsafe { CStr::from_ptr(value).to_string_lossy().into_owned() };
    unsafe { g_free(value.cast()) };
    Some(copy)
}
