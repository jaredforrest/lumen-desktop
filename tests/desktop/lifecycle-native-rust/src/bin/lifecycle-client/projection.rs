use super::*;

pub(super) fn attach(
    window: &gtk::ApplicationWindow,
    label: &gtk::Label,
    state: &State,
    index: usize,
) {
    let input = gtk::EventBox::new();
    input.add(label);
    window.add(&input);
    let root = state.root.clone();
    let allocation_root = root.clone();
    window.connect_size_allocate(move |_, allocation| {
        fs::write(
            allocation_root.join(format!("allocation-{index}.json")),
            json!({"index":index,"width":allocation.width(),"height":allocation.height()})
                .to_string(),
        )
        .expect("owned allocation evidence");
    });
    input.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
    input.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::POINTER_MOTION_MASK);
    let sequence = Rc::new(Cell::new(0_u64));
    let event_root = root.clone();
    let event_sequence = sequence.clone();
    input.connect_enter_notify_event(move |widget, event| {
            let serial = event_sequence.get().checked_add(1).expect("pointer sequence");
            event_sequence.set(serial);
            fs::write(event_root.join(format!("pointer-{index}.json")),
                json!({"index":index,"sequence":serial,"kind":"enter","time":event.time(),"position":event.position(),
                        "width":widget.allocated_width(),"height":widget.allocated_height()}).to_string()).expect(
                "owned pointer enter");
            gtk::glib::Propagation::Proceed
        });
    let event_root = root.clone();
    input.connect_motion_notify_event(move |widget, event| {
            let serial = sequence.get().checked_add(1).expect("pointer sequence");
            sequence.set(serial);
            fs::write(event_root.join(format!("pointer-{index}.json")),
                json!({"index":index,"sequence":serial,"kind":"motion","time":event.time(),"position":event.position(),
                        "width":widget.allocated_width(),"height":widget.allocated_height()}).to_string()).expect(
                "owned pointer motion");
            gtk::glib::Propagation::Proceed
        });
    let root = state.root.clone();
    input.connect_button_press_event(move |_, event| {
            let mut journal = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(root.join("clicks.jsonl"))
                .expect("owned pointer journal");
            assert!(journal.metadata().expect("journal metadata").len() < 65536);
            writeln!(journal, "{}", json!({"index":index,"type":format!("{:?}",event.event_type()),"time":event.time(),
                        "button":event.button(),"position":event.position()})).expect("owned pointer evidence");
            gtk::glib::Propagation::Stop
        });
}
