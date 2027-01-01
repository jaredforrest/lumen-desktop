use super::*;
const SOURCES: &[(&str, &[u8])] = &[
    (
        "../../fixture-support/controls/child_group.rs",
        include_bytes!("../../fixture-support/controls/child_group.rs"),
    ),
    (
        "../../fixture-support/managed_launch.rs",
        include_bytes!("../../fixture-support/managed_launch.rs"),
    ),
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
    (
        "../../fixture-support/source_hashes.rs",
        include_bytes!("../../fixture-support/source_hashes.rs"),
    ),
];
#[cfg(test)]
const EXTERNAL: &[&str] = &[
    "../../fixture-support/controls/child_group.rs",
    "../../fixture-support/managed_launch.rs",
    "../../fixture-support/source_hashes.rs",
    "../../fixture-support/owned_process.rs",
    "../../fixture-support/owned_session.rs",
];
#[path = "../../fixture-support/source_hashes.rs"]
mod source_hashes;
pub(super) use source_hashes::hashes;
