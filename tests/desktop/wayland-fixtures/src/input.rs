use super::*;
impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        e: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &Handle,
    ) {
        match e {
            wl_keyboard::Event::Enter { surface, .. } => {
                s.focus = s
                    .windows
                    .iter()
                    .position(|w| w.as_ref().is_some_and(|row| row.surface == surface));
                println!("enter {}", s.focus.map_or(-1, |id| id as i32));
            }
            wl_keyboard::Event::Leave { .. } => s.focus = None,
            wl_keyboard::Event::Key { key, state, .. } => println!(
                "key {} {key} {}",
                s.focus.map_or(-1, |id| id as i32),
                u32::from(state)
            ),
            _ => (),
        }
    }
}
impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_pointer::WlPointer,
        e: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &Handle,
    ) {
        match e {
            wl_pointer::Event::Enter {
                surface_x: x,
                surface_y: y,
                ..
            } => println!("enter {x:.2} {y:.2}"),
            wl_pointer::Event::Motion {
                surface_x: x,
                surface_y: y,
                ..
            } => println!("motion {x:.2} {y:.2}"),
            _ => (),
        }
    }
}
impl Dispatch<locked::ZwpLockedPointerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &locked::ZwpLockedPointerV1,
        e: locked::Event,
        _: &(),
        _: &Connection,
        _: &Handle,
    ) {
        match e {
            locked::Event::Locked => println!("locked"),
            locked::Event::Unlocked => println!("unlocked"),
            _ => (),
        }
    }
}
impl Dispatch<confined::ZwpConfinedPointerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &confined::ZwpConfinedPointerV1,
        e: confined::Event,
        _: &(),
        _: &Connection,
        _: &Handle,
    ) {
        match e {
            confined::Event::Confined => println!("confined"),
            confined::Event::Unconfined => println!("unconfined"),
            _ => (),
        }
    }
}
impl State {
    pub fn pointer_cmd(&mut self, q: &Handle, c: u8) -> Result<()> {
        let surface = self.window(0)?.surface.clone();
        let manager = self.constraints.as_ref().ok_or("missing constraints")?;
        let pointer = self.pointer.as_ref().ok_or("missing pointer")?;
        let lifetime = constraints::Lifetime::Persistent;
        match c {
            b'l' => {
                self.locked = Some(manager.lock_pointer(&surface, pointer, None, lifetime, q, ()))
            }
            b'c' => {
                self.confined =
                    Some(manager.confine_pointer(&surface, pointer, None, lifetime, q, ()))
            }
            b'u' => {
                if let Some(lock) = self.locked.take() {
                    lock.destroy();
                }
                if let Some(confine) = self.confined.take() {
                    confine.destroy();
                }
            }
            _ => return Err("invalid pointer command".into()),
        }
        surface.commit();
        Ok(())
    }
}
