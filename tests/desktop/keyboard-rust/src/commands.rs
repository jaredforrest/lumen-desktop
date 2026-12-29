use super::Keyboard;
use std::io::{self, BufRead, Read};
fn parse(line: &str) -> Option<(u32, bool, u32, u32)> {
    let mut fields = line.strip_suffix('\n')?.split_ascii_whitespace();
    let op = fields.next()?;
    let serial = fields.next()?.parse().ok()?;
    let value = fields.next()?.parse::<u32>().ok()?;
    let pressed = fields.next()?.parse().ok()?;
    if serial == 0 || fields.next().is_some() {
        return None;
    }
    match op {
        "k" if value <= 255 && pressed <= 1 => Some((serial, true, value, pressed)),
        "m" if value & !(1 | 4 | 8 | 64 | 128) == 0 && pressed == 0 => {
            Some((serial, false, value, 0))
        }
        _ => None,
    }
}
pub(super) fn input(keyboard: &Keyboard, mut sync: impl FnMut() -> bool) -> u8 {
    let mut input = io::stdin().lock();
    let mut line = String::new();
    loop {
        line.clear();
        match input.by_ref().take(127).read_line(&mut line) {
            Ok(0) => return 0,
            Err(_) => return 2,
            _ => (),
        }
        let Some((serial, key, value, pressed)) = parse(&line) else {
            eprintln!("invalid keyboard command; no acknowledgement");
            return 2;
        };
        if key {
            keyboard.key(0, value, pressed);
        } else {
            keyboard.modifiers(value, 0, 0, 0);
        }
        if !sync() {
            return 1;
        }
        println!("ack {serial}");
    }
}
#[test]
fn only_synchronized_commands() {
    assert_eq!(parse("k 1 255 1\n"), Some((1, true, 255, 1)));
    assert_eq!(parse("m 7 205 0\n"), Some((7, false, 205, 0)));
    for invalid in [
        "k 0 1 1\n",
        "k 1 256 1\n",
        "k 1 1 2\n",
        "k 2 1 1 junk\n",
        "m 1 2 0\n",
        "m 1 4 1\n",
        "k 1 1 1",
        "z 1 1 0\n",
    ] {
        assert!(parse(invalid).is_none());
    }
}
