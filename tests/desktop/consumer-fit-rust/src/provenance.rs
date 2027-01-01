use super::*;
const SOURCES: &[(&str, &[u8])] = &[
    (
        "../../fixture-support/owned_session.rs",
        include_bytes!("../../fixture-support/owned_session.rs"),
    ),
    (
        "../../fixture-support/owned_process.rs",
        include_bytes!("../../fixture-support/owned_process.rs"),
    ),
    ("cases.rs", include_bytes!("cases.rs")),
    ("driver.rs", include_bytes!("driver.rs")),
    ("main.rs", include_bytes!("main.rs")),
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
    paths.push("../../fixture-support/owned_process.rs".to_owned());
    paths.push("../../fixture-support/owned_session.rs".to_owned());
    paths.sort();
    assert_eq!(paths, hashes().into_keys().collect::<Vec<_>>());
}
