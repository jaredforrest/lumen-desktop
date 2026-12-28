use super::*;
impl Driver {
    pub(super) fn lock(&mut self) -> Result<Managed> {
        self.ipc("preview", &[])?;
        self.wait_for("preview before lock", || {
            Ok(self.state()?["showing"] == true)
        })?;
        let locker = Managed::launch(
            &self.opt.lock,
            &[],
            &self.vars,
            &self.out.join("lock.log"),
            true,
        )?;
        self.wait_for("session lock precedence", || {
            let state = self.state()?;
            Ok(state["lock"]["known"] == true
                && state["lock"]["locked"] == true
                && state["showing"] == false)
        })?;
        self.ipc("preview", &[])?;
        self.key(&["z"])?;
        let locked = self.state()?;
        require(
            locked["lock"]["locked"] == true && locked["showing"] == false,
            format!("Preview bypassed lock: {locked}"),
        )?;
        Ok(locker)
    }
    pub(super) fn unlock(&mut self, locker: &mut Managed) -> Result<()> {
        let input = locker
            .0
            .stdin
            .as_mut()
            .ok_or("Lock client stdin unavailable")?;
        input.write_all(b"u\n")?;
        input.flush()?;
        require(
            wait("authorized unlock", || {
                Ok(locker.0.try_wait()?.map(|status| status.success()))
            })?,
            "Lock client refused authorized unlock",
        )?;
        locker.0.stdin.take();
        self.after_unlock()?;
        Ok(())
    }
}
impl Driver {
    fn after_unlock(&mut self) -> Result<()> {
        self.wait_for("saver permission after unlock", || {
            Ok(self.state()?["permitted"] == true)
        })?;
        require(
            self.state()?["showing"] == false,
            "Saver remained after unlock",
        )?;
        self.ipc("preview", &[])?;
        self.wait_for("preview after unlock", || {
            Ok(self.state()?["showing"] == true)
        })?;
        self.key(&["-k", "Escape"])?;
        self.wait_for("preview dismissed after unlock", || {
            Ok(self.state()?["showing"] == false)
        })?;
        Ok(())
    }
}
