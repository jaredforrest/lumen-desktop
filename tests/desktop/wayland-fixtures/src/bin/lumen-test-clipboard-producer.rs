use device::ZwlrDataControlDeviceV1 as Device;
use std::{fs::File, io::Write, time::Duration};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat::WlSeat},
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1 as device,
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1 as Manager,
    zwlr_data_control_offer_v1::ZwlrDataControlOfferV1 as Offer,
    zwlr_data_control_source_v1::{Event, ZwlrDataControlSourceV1 as Source},
};

struct Producer {
    text: Vec<u8>,
    rich: bool,
    delay: Duration,
}
impl Producer {
    fn new(input: &[u8], ms: u64) -> Self {
        let rich = matches!(input, b"@html-first" | b"@html-only");
        let text = match input {
            b"@oversize" => vec![b'X'; 262145],
            _ if rich => b"Synthetic plain preferred".to_vec(),
            _ => input.to_vec(),
        };
        Self {
            text,
            rich,
            delay: Duration::from_millis(ms),
        }
    }
    fn content(&self, mime: &str) -> &[u8] {
        match mime {
            "text/html" if self.rich => b"<b>Synthetic rich payload</b>",
            _ if mime.starts_with("text/") => &self.text,
            _ => b"1",
        }
    }
}
delegate_noop!(Producer: ignore Manager);
delegate_noop!(Producer: ignore WlSeat);
delegate_noop!(Producer: ignore Offer);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Producer {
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
impl Dispatch<Device, ()> for Producer {
    fn event(
        _: &mut Self,
        _: &Device,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let device::Event::DataOffer { id } = event {
            id.destroy();
        }
    }
    wayland_client::event_created_child!(Producer, Device, [device::EVT_DATA_OFFER_OPCODE => (Offer, ())]);
}
impl Dispatch<Source, ()> for Producer {
    fn event(
        state: &mut Self,
        _: &Source,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::Send { mime_type, fd } => {
                println!("send {mime_type}");
                std::thread::sleep(state.delay);
                let _ = File::from(fd).write_all(state.content(&mime_type));
            }
            Event::Cancelled => println!("cancelled"),
            _ => (),
        }
    }
}
fn formats(input: &[u8]) -> &'static [&'static str] {
    match input {
        b"@html-only" => &["text/html"],
        b"@html-first" => &["text/html", "text/plain"],
        _ => &["text/plain;charset=utf-8", "text/plain"],
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if !(1..=3).contains(&args.len()) {
        std::process::exit(2);
    }
    let input = args[0].as_encoded_bytes();
    let delay = args
        .get(2)
        .and_then(|s| s.to_str()?.parse::<u32>().ok())
        .unwrap_or(0);
    let mut state = Producer::new(input, delay.into());
    let conn = Connection::connect_to_env().unwrap_or_else(|_| std::process::exit(3));
    let (globals, mut queue) =
        registry_queue_init::<Producer>(&conn).unwrap_or_else(|_| std::process::exit(4));
    let q = queue.handle();
    let manager: Manager = globals
        .bind(&q, 1..=2, ())
        .unwrap_or_else(|_| std::process::exit(4));
    let seat: WlSeat = globals
        .bind(&q, 1..=1, ())
        .unwrap_or_else(|_| std::process::exit(4));
    let device = manager.get_data_device(&seat, &q, ());
    let source = manager.create_data_source(&q, ());
    for mime in formats(input) {
        source.offer((*mime).into());
    }
    if let Some(extra) = args.get(1).filter(|s| *s != "-") {
        source.offer(extra.to_string_lossy().into_owned());
    }
    device.set_selection(Some(&source));
    conn.flush().unwrap_or_else(|_| std::process::exit(5));
    println!("ready");
    while queue.blocking_dispatch(&mut state).is_ok() {}
}

#[test]
fn offers_and_payloads() {
    let rich = Producer::new(b"@html-first", 0);
    assert_eq!(formats(b"@html-first"), ["text/html", "text/plain"]);
    assert_eq!(formats(b"@html-only"), ["text/html"]);
    assert_eq!(rich.content("text/plain"), b"Synthetic plain preferred");
    assert_eq!(rich.content("text/html"), b"<b>Synthetic rich payload</b>");
    assert_eq!(rich.content("application/x-sensitive"), b"1");
    assert_eq!(Producer::new(b"@oversize", 0).text.len(), 262145);
    assert_eq!(Producer::new(b"\xff", 0).content("text/plain"), b"\xff");
}
