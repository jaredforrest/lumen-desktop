use super::*;
pub(crate) fn hashes() -> BTreeMap<&'static str, String> {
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
    paths.extend(EXTERNAL.iter().map(|s| s.to_string()));
    paths.sort();
    assert_eq!(paths.len(), SOURCES.len());
    assert_eq!(paths, hashes().into_keys().collect::<Vec<_>>());
}
