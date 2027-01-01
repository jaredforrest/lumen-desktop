use super::*;
const SOURCES: &[(&str, &[u8])] = &[
    (
        "../../fixture-support/group_cleanup.rs",
        include_bytes!("../../fixture-support/group_cleanup.rs"),
    ),
    (
        "../../fixture-support/wayland_sockets.rs",
        include_bytes!("../../fixture-support/wayland_sockets.rs"),
    ),
    (
        "../../fixture-support/copy_assets.rs",
        include_bytes!("../../fixture-support/copy_assets.rs"),
    ),
    ("checks.rs", include_bytes!("checks.rs")),
    ("client.rs", include_bytes!("client.rs")),
    ("confirmation.rs", include_bytes!("confirmation.rs")),
    ("main.rs", include_bytes!("main.rs")),
    ("process.rs", include_bytes!("process.rs")),
    ("provenance.rs", include_bytes!("provenance.rs")),
    ("report.rs", include_bytes!("report.rs")),
    ("session.rs", include_bytes!("session.rs")),
    ("startup.rs", include_bytes!("startup.rs")),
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
    paths.push("../../fixture-support/group_cleanup.rs".to_owned());
    paths.push("../../fixture-support/wayland_sockets.rs".to_owned());
    paths.push("../../fixture-support/copy_assets.rs".to_owned());
    paths.sort();
    assert_eq!(paths, hashes().into_keys().collect::<Vec<_>>());
}
