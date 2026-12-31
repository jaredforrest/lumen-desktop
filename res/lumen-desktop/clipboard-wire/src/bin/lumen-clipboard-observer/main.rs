//! Only forward new, non-sensitive plain text from the exact selected offer.
mod transfer;
use lumen_clipboard_wire::{Device, Manager, Offer, WlSeat, connect, device, offer};
use std::{
    io::{self, Write},
    process::ExitCode,
    sync::Mutex,
};
use transfer::Transfer;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, globals::GlobalListContents,
    protocol::wl_registry,
};

#[derive(Default)]
struct Formats {
    mime: Option<&'static str>,
    sensitive: bool,
}
impl Formats {
    fn observe(&mut self, mime: &str) {
        match mime {
            "x-kde-passwordManagerHint" | "application/x-keepassxc" => self.sensitive = true,
            "text/plain;charset=utf-8" => self.mime = Some("text/plain;charset=utf-8"),
            "text/plain" if self.mime.is_none() => self.mime = Some("text/plain"),
            _ => (),
        }
    }
    fn selected(&self) -> Option<&'static str> {
        if self.sensitive { None } else { self.mime }
    }
}

#[derive(Default)]
struct Observer {
    acknowledged: bool,
    done: bool,
    generation: u64,
    pending: Option<Transfer>,
}
impl Observer {
    fn selection(&mut self, id: Option<Offer>) -> io::Result<()> {
        self.pending = None;
        self.generation = self.generation.wrapping_add(1);
        if !self.acknowledged {
            self.acknowledged = true;
            if let Some(proxy) = id {
                proxy.destroy();
            }
            let mut out = io::stdout().lock();
            out.write_all(&[1, 0, 0, 0, 0])?;
            return out.flush();
        }
        if let Some(proxy) = id {
            let mime = proxy
                .data::<Mutex<Formats>>()
                .and_then(|m| m.lock().ok()?.selected());
            if let Some(mime) = mime {
                self.pending = Some(Transfer::receive(proxy, mime)?);
            } else {
                proxy.destroy();
            }
        }
        Ok(())
    }
}
delegate_noop!(Observer: ignore Manager);
delegate_noop!(Observer: ignore WlSeat);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Observer {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<Device, ()> for Observer {
    fn event(
        state: &mut Self,
        _: &Device,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            device::Event::Selection { id } if !state.done => {
                state.done = state.selection(id).is_err()
            }
            device::Event::PrimarySelection { id: Some(offer) } => offer.destroy(),
            device::Event::Finished => state.done = true,
            _ => (),
        }
    }
    wayland_client::event_created_child!(Observer, Device,
        [device::EVT_DATA_OFFER_OPCODE => (Offer, Mutex::new(Formats::default()))]);
}
impl Dispatch<Offer, Mutex<Formats>> for Observer {
    fn event(
        state: &mut Self,
        _: &Offer,
        event: offer::Event,
        data: &Mutex<Formats>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = event {
            match data.lock() {
                Ok(mut formats) => formats.observe(&mime_type),
                Err(_) => state.done = true,
            }
        }
    }
}
fn main() -> ExitCode {
    match connect::<Observer>(2) {
        Ok((mut queue, _manager, _device)) => {
            let _ = transfer::observe(&mut queue, &mut Observer::default());
            ExitCode::FAILURE
        }
        Err(code) => code.into(),
    }
}
#[test]
fn reject_secrets_and_rich_only() {
    for sensitive in ["x-kde-passwordManagerHint", "application/x-keepassxc"] {
        let mut formats = Formats::default();
        formats.observe("text/html");
        assert_eq!(formats.selected(), None);
        formats.observe("text/plain;charset=utf-8");
        formats.observe("text/plain");
        assert_eq!(formats.selected(), Some("text/plain;charset=utf-8"));
        formats.observe(sensitive);
        formats.observe("text/plain;charset=utf-8");
        assert_eq!(formats.selected(), None);
    }
}
