use super::*;

pub(super) fn gesture(
    f: &mut Fixture,
    pointer: usize,
    log: &std::path::Path,
    serial: &mut u32,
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
