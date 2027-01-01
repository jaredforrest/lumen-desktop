use super::*;

pub(super) struct DragInput<'a> {
    pub pointer: usize,
    pub log: &'a std::path::Path,
    pub serial: &'a mut u32,
}
pub(super) fn gesture(
    f: &mut Fixture,
    DragInput {
        pointer,
        log,
        serial,
    }: DragInput<'_>,
    start: (i64, i64),
    end: (i64, i64),
    dwell: bool,
) -> Result<()> {
    request(f, "seat seat0 cursor set 0 0", None)?;
    *serial += 1;
    lock::pointer(
        f,
        pointer,
        log,
        *serial,
        &format!("m {} {}\np\n", start.0, start.1),
    )?;
    *serial += 1;
    lock::pointer(
        f,
        pointer,
        log,
        *serial,
        &format!("m {} {}\n", end.0 - start.0, end.1 - start.1),
    )?;
    if dwell {
        std::thread::sleep(std::time::Duration::from_millis(350));
    }
    *serial += 1;
    lock::pointer(f, pointer, log, *serial, "r\n")
}
