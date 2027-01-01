use lumen_clipboard_wire::{Device, WireEvent, Manager, Offer, WlSeat, connect, device, source};
use source::ZwlrDataControlSourceV1 as Source;
use std::{fs::File, io::Write, process::ExitCode};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};

const URIS: &str = "text/uri-list";
const GNOME: &str = "x-special/gnome-copied-files";
const KDE: &str = "application/x-kde-cutselection";
struct Files {
    uris: Vec<u8>,
    gnome: Vec<u8>,
    cut: bool,
    done: bool,
}
impl Files {
    fn new(action: &[u8], files: &[&[u8]]) -> Option<Self> {
        let cut = match action {
            b"copy" => false,
            b"move" => true,
            _ => return None,
        };
        if files.is_empty() {
            return None;
        }
        let mut gnome = if cut {
            b"cut".to_vec()
        } else {
            b"copy".to_vec()
        };
        let mut uris = Vec::new();
        for uri in files {
            if !uri.starts_with(b"file:///") || uri.contains(&b'\n') || uri.contains(&b'\r') {
                return None;
            }
            gnome.push(b'\n');
            gnome.extend_from_slice(uri);
            uris.extend_from_slice(uri);
            uris.extend_from_slice(b"\r\n");
        }
        Some(Self {
            uris,
            gnome,
            cut,
            done: false,
        })
    }
    fn payload(&self, mime: &str) -> &[u8] {
        match mime {
            GNOME => &self.gnome,
            KDE if self.cut => b"1",
            KDE => b"0",
            _ => &self.uris,
        }
    }
}
delegate_noop!(Files: ignore Manager);
delegate_noop!(Files: ignore WlSeat);
delegate_noop!(Files: ignore Offer);
impl WireEvent<Files> for Device {
    type Data = ();
    fn receive(state: &mut Files, event: Self::Event, _: &()) {
        match event {
            device::Event::Selection { id: Some(offer) } => offer.destroy(),
            device::Event::Finished => state.done = true,
            _ => (),
        }
    }
    wayland_client::event_created_child!(Files, Device, [device::EVT_DATA_OFFER_OPCODE => (Offer, ())]);
}
impl<I: WireEvent<Files>> Dispatch<I, I::Data> for Files {
    fn event(
        state: &mut Self,
        _: &I,
        event: I::Event,
        data: &I::Data,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        I::receive(state, event, data);
    }
    fn event_created_child(
        opcode: u16,
        queue: &QueueHandle<Self>,
    ) -> std::sync::Arc<dyn wayland_client::backend::ObjectData> {
        I::event_created_child(opcode, queue)
    }
}
impl WireEvent<Files> for Source {
    type Data = ();
    fn receive(state: &mut Files, event: Self::Event, _: &Self::Data) {
        match event {
            source::Event::Send { mime_type, fd } => {
                let _ = File::from(fd).write_all(state.payload(&mime_type));
            }
            source::Event::Cancelled => state.done = true,
            _ => (),
        }
    }
}
fn run(mut state: Files) -> Result<(), ()> {
    let (mut queue, manager, device) = connect::<Files>(1).map_err(|_| ())?;
    let source = manager.create_data_source(&queue.handle(), ());
    for mime in [URIS, GNOME, KDE] {
        source.offer(mime.into());
    }
    device.set_selection(Some(&source));
    queue.roundtrip(&mut state).map_err(|_| ())?;
    println!("ready");
    while !state.done && queue.blocking_dispatch(&mut state).is_ok() {}
    Ok(())
}
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let raw: Vec<_> = args.iter().map(|a| a.as_encoded_bytes()).collect();
    let Some(files) = raw
        .split_first()
        .and_then(|(op, list)| Files::new(op, list))
    else {
        return 2.into();
    };
    match run(files) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
#[test]
fn formats() {
    let files: &[&[u8]] = &[b"file:///a", b"file:///a%20b"];
    for (op, prefix, kde) in [("copy", "copy", "0"), ("move", "cut", "1")] {
        let selection = Files::new(op.as_bytes(), files).unwrap();
        assert_eq!(selection.payload(KDE), kde.as_bytes());
        assert_eq!(
            selection.payload(GNOME),
            format!("{prefix}\nfile:///a\nfile:///a%20b").as_bytes()
        );
        assert_eq!(selection.payload(URIS), b"file:///a\r\nfile:///a%20b\r\n");
    }
}
#[test]
fn refuses_invalid_lists() {
    assert!(Files::new(b"copy", &[]).is_none());
    assert!(Files::new(b"cut", &[b"file:///a"]).is_none());
    for bad in ["file://server", "file:///a\nb", "file:///a\rb", "https://a"] {
        assert!(Files::new(b"move", &[b"file:///a", bad.as_bytes()]).is_none());
    }
}

#[test]
fn both_shutdown_events_stop_the_source() {
    let mut files = Files::new(b"copy", &[b"file:///a"]).unwrap();
    <Device as WireEvent<Files>>::receive(&mut files, device::Event::Finished, &());
    assert!(files.done);
    files.done = false;
    <Source as WireEvent<Files>>::receive(&mut files, source::Event::Cancelled, &());
    assert!(files.done);
}
