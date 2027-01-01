use std::process::{Child, Command};

pub(super) struct Owners(pub(super) Vec<Child>);
impl Drop for Owners {
    fn drop(&mut self) {
        for child in &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
pub(super) fn owners() -> Owners {
    Owners(
        (0..2)
            .map(|_| Command::new("sleep").arg("30").spawn().unwrap())
            .collect(),
    )
}
