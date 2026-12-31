use super::*;

pub(super) fn write(o: &Options, f: &mut Session, checks: &mut Vec<&'static str>) -> Result<()> {
    if o.effects {
        let log = fs::read_to_string(f.out.join("sway.log"))?;
        for text in [
            "Creating scenefx FX renderer",
            "Using OpenGL ES",
            "GL renderer: llvmpipe",
            "FX RENDERER: Shaders Initialized Successfully",
            "Trying udmabuf allocator",
            "Created GL FBO for buffer",
        ] {
            ensure(
                log.contains(text),
                format!("Effects renderer proof missing {text}"),
            )?;
        }
    }
    save(
        &f.out.join("result.json"),
        &json!({
            "passed":true,"checks":checks,"effects":o.effects,
            "sourceRevision":o.source_revision,
            "fixtureSha256":sha_file(&o.source.join("tests/desktop/capture-native-rust/src/main.rs"))?,
            "packages":{"launcher":s(&o.launcher),"compositor":s(&o.sway),"pointer":s(&o.pointer)},
            "scope":"Actual full shell, private real generated audio graph; no hardware, host graph, permission or \
                global idle claim"
        }),
    )?;
    save(
        &f.out.join("child-status-before-cleanup.json"),
        &f.process_status(),
    )?;
    println!("PASS actual full capture menu {} checks", checks.len());
    Ok(())
}
