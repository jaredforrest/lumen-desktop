use super::{Proxy, STATE, keyboard, null_mut};
pub struct Repeat {
    timer: u32,
    key: u32,
    rate: i32,
    delay: i32,
}
impl Default for Repeat {
    fn default() -> Self {
        Self {
            timer: 0,
            key: 0,
            rate: 25,
            delay: 500,
        }
    }
}
impl Repeat {
    pub fn configure(&mut self, rate: i32, delay: i32) {
        self.rate = rate;
        self.delay = delay;
        if rate <= 0 {
            self.stop();
        }
    }
    pub fn stop(&mut self) {
        if self.timer != 0 {
            // SAFETY: the source belongs to this thread and is removed once.
            unsafe {
                glib_sys::g_source_remove(self.timer);
            }
            self.timer = 0;
        }
    }
    fn schedule(&mut self, ms: i32) {
        // SAFETY: callback lives for the whole GTK loop and carries no data pointer.
        self.timer = unsafe { glib_sys::g_timeout_add(ms.max(1) as u32, Some(tick), null_mut()) };
    }
}
extern "C" fn tick(_: Proxy) -> i32 {
    let key = STATE.with_borrow_mut(|s| {
        s.repeat.timer = 0;
        s.repeat.key
    });
    keyboard::dispatch(key, true, 0);
    STATE.with_borrow_mut(|s| {
        if !s.window.is_null() && s.repeat.rate > 0 && s.repeat.timer == 0 {
            s.repeat.schedule(1000 / s.repeat.rate);
        }
    });
    0
}
pub fn key(key: u32, pressed: bool, time: u32) {
    if key > u32::from(u16::MAX) - 8 {
        return;
    }
    STATE.with_borrow_mut(|s| {
        if pressed || key == s.repeat.key {
            s.repeat.stop();
        }
    });
    keyboard::dispatch(key, pressed, time);
    STATE.with_borrow_mut(|s| {
        if pressed && !s.window.is_null() && s.repeat.rate > 0 && s.keys.repeats(key) {
            s.repeat.key = key;
            s.repeat.schedule(s.repeat.delay);
        }
    });
}
