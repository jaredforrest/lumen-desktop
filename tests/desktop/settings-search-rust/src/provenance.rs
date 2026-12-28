use super::*;
const SOURCES: &[(&str, &[u8])] = &[
    ("checks.rs", include_bytes!("checks.rs")),
    ("driver.rs", include_bytes!("driver.rs")),
    ("interaction.rs", include_bytes!("interaction.rs")),
    ("main.rs", include_bytes!("main.rs")),
    ("options.rs", include_bytes!("options.rs")),
    ("process.rs", include_bytes!("process.rs")),
    ("provenance.rs", include_bytes!("provenance.rs")),
    ("session.rs", include_bytes!("session.rs")),
    ("setup.rs", include_bytes!("setup.rs")),
];
pub(super) fn hashes() -> BTreeMap<&'static str, String> {
    SOURCES
        .iter()
        .map(|&(name, source)| (name, format!("{:x}", Sha256::digest(source))))
        .collect()
}
#[test]
fn every_module_has_provenance() {
    let mut paths: Vec<_> = fs::read_dir("src")
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".rs"))
        .collect();
    paths.sort();
    assert_eq!(paths, hashes().into_keys().collect::<Vec<_>>());
}
