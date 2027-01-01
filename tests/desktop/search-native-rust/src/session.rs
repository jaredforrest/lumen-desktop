use super::*;
#[path = "../../fixture-support/display/compositor.rs"]
mod compositor;
include!("../../fixture-support/display/session.rs");
include!("../../fixture-support/display/existing.rs");

impl Drop for Session {
    fn drop(&mut self) {
        for managed in self.children.iter_mut().rev() {
            if managed.child.try_wait().ok().flatten().is_none() {
                unsafe {
                    libc::killpg(managed.child.id() as i32, libc::SIGTERM);
                }
            }
        }
        for managed in self.children.iter_mut().rev() {
            let until = Instant::now() + Duration::from_secs(5);
            while managed.child.try_wait().ok().flatten().is_none() {
                if Instant::now() >= until {
                    unsafe {
                        libc::killpg(managed.child.id() as i32, libc::SIGKILL);
                    }
                    let _ = managed.child.wait();
                    break;
                }
                pause(20);
            }
        }
    }
}
