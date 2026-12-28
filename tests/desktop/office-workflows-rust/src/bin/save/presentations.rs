use super::*;
pub(super) fn check(o: &Options, corpus: &corpus::Corpus, records: &mut Vec<Value>) -> Result<()> {
    let original = o.output.join("deck-format-source.pptx");
    let created = invoke(
        &o.deck,
        &run_args(&corpus.deck, &original, "--save", None, "--in"),
        &o.output,
        "deck-format-create",
    )?;
    ensure(
        created.status.success() && formats::package_kind(&original) == "pptx",
        "Presentation source invalid",
    )?;
    let original_hash = formats::digest(&original)?;
    refusals(o, &original, &original_hash, records)?;
    conversions(o, &original, &original_hash, records)
}
fn refusals(
    o: &Options,
    original: &Path,
    original_hash: &str,
    records: &mut Vec<Value>,
) -> Result<()> {
    for (label, name, data) in [
        ("inferred", "file.saveAs", json!({})),
        (
            "explicit-native",
            "file.export",
            json!({"format":"deckcraft"}),
        ),
        (
            "unknown-format",
            "file.export",
            json!({"format":"imaginary"}),
        ),
    ] {
        let target = o.output.join(format!("{label}.odp"));
        fs::write(&target, b"Existing destination sentinel")?;
        let before = formats::digest(&target)?;
        let mut data = data;
        data["path"] = json!(target.display().to_string());
        let mut args = vec![
            "run".to_owned(),
            "--in".to_owned(),
            original.display().to_string(),
        ];
        args.extend(actions(&[(name.to_owned(), data)]));
        let result = invoke(&o.deck, &args, &o.output, label)?;
        let stderr = String::from_utf8_lossy(&result.stderr);
        ensure(
            !stderr.contains("unknown option") && !stderr.contains("unknown command"),
            "Fixture missed format dispatch",
        )?;
        ensure(
            !result.status.success()
                && formats::digest(&target)? == before
                && formats::digest(&original)? == original_hash,
            "Unsupported format altered source or target",
        )?;
        records.push(json!({"case":label,"passed":true}));
    }
    Ok(())
}
fn conversions(
    o: &Options,
    original: &Path,
    original_hash: &str,
    records: &mut Vec<Value>,
) -> Result<()> {
    for (suffix, expected) in [
        ("deckcraft", "deck-native"),
        ("slidecraft", "deck-native"),
        ("PPTX", "pptx"),
        ("potx", "pptx"),
        ("ppsx", "pptx"),
        ("pdf", "pdf"),
    ] {
        let target = o.output.join(format!("copy.{suffix}"));
        let result = invoke(
            &o.deck,
            &[
                "convert".into(),
                original.display().to_string(),
                target.display().to_string(),
            ],
            &o.output,
            &format!("convert-{suffix}"),
        )?;
        ensure(
            result.status.success()
                && formats::package_kind(&target) == expected
                && formats::digest(&original)? == original_hash,
            "Declared format mismatch",
        )?;
        records.push(json!({"case":format!("declared-{suffix}"),"passed":true}));
    }
    let target = o.output.join("unsupported.odp");
    let result = invoke(
        &o.deck,
        &[
            "convert".into(),
            original.display().to_string(),
            target.display().to_string(),
        ],
        &o.output,
        "convert-odp",
    )?;
    ensure(
        !result.status.success()
            && !target.exists()
            && formats::digest(&original)? == original_hash,
        "Unsupported convert emitted output",
    )?;
    records.push(json!({"case":"unsupported-convert-has-no-output","passed":true}));
    Ok(())
}
