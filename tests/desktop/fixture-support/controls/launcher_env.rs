use std::collections::BTreeMap;
use std::str::Utf8Error;

pub fn parse(data: &[u8]) -> Result<BTreeMap<String, String>, Utf8Error> {
    Ok(std::str::from_utf8(data)?
        .split('\0')
        .filter_map(|entry| entry.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect())
}

#[test]
fn preserves_equals_and_last_value() {
    let parsed = parse(b"A=1\0B=\0A=2=3\0").unwrap();
    assert_eq!(parsed["A"], "2=3");
    assert_eq!(parsed["B"], "");
    assert!(parse(&[255]).is_err());
}
