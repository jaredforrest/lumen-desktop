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
    (
        "../../fixture-support/source_hashes.rs",
        include_bytes!("../../fixture-support/source_hashes.rs"),
    ),
    (
        "../../fixture-support/private_bus.rs",
        include_bytes!("../../fixture-support/private_bus.rs"),
    ),
];
#[cfg(test)]
const EXTERNAL: &[&str] = &[
    "../../fixture-support/source_hashes.rs",
    "../../fixture-support/private_bus.rs",
];
#[path = "../../fixture-support/source_hashes.rs"]
mod source_hashes;
pub(super) use source_hashes::hashes;
