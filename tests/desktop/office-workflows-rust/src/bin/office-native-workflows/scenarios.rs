use super::*;
pub(super) fn run(mut fixture: Native) -> Result<()> {
    let before = fixture.start()?;
    edit(&mut fixture, &before)?;
    probe(&mut fixture)?;
    close(&mut fixture)?;
    if fixture.options.effects {
        let log = fs::read_to_string(fixture.out("sway.log"))?;
        let required = [
            "Creating scenefx FX renderer",
            "Using OpenGL ES",
            "GL renderer: llvmpipe",
            "FX RENDERER: Shaders Initialized Successfully",
            "Trying udmabuf allocator",
            "Created GL FBO for buffer",
        ];
        ensure(
            required.iter().all(|marker| log.contains(marker)),
            "Software effects renderer proof missing",
        )?;
        fixture.set_fact("softwareEffectsProof", json!(required));
        fixture.checks.push(
            "No-DRI software effects compositor initializes shaders, udmabuf and real rendered framebuffers".into());
    }
    fixture.screenshot("opened.png")?;
    let paint = if fixture.facts["nativeCloseCompleted"] == true {
        fixture.facts["completedPaint"]
            .as_str()
            .unwrap_or("reopened.png")
    } else {
        "opened.png"
    };
    let paint_path = fixture.out(paint);
    let (width, height, nonblack) = rasters::nonblack_pixels(&paint_path)?;
    ensure(
        nonblack > width * height / 4,
        "Native application paint is blank",
    )?;
    fixture.set_fact("paintEvidence", json!(paint));
    fixture.set_fact("paintedNonBlackPixels", json!(nonblack));
    save(&fixture.out("tree-opened.json"), &fixture.tree()?)?;
    save(
        &fixture.out("result.json"),
        &json!({"passed":true,"phase":if fixture.checks.len()>1{"native_partial"}
                else{"startup_only"},"app":fixture.options.app,"workflowComplete":false,"checks":fixture.checks,
                "facts":fixture.facts,"source":fixture.options.source_sha}),
    )?;
    Ok(())
}
fn edit(fixture: &mut Native, before: &str) -> Result<()> {
    if fixture.options.history_probe {
        if fixture.options.app == "writer" {
            fixture.history()?;
        } else {
            fixture.provider_history()?;
        }
    } else {
        match fixture.options.app.as_str() {
            "writer" => fixture.writer_basic(before)?,
            "sheet" => fixture.sheet_basic(before)?,
            "slides" => fixture.slides_basic(before)?,
            _ => unreachable!(),
        };
    }
    Ok(())
}
fn probe(fixture: &mut Native) -> Result<()> {
    if fixture.options.new_saveas {
        fixture.new_saveas()?;
    }
    if fixture.options.picker_ownership {
        fixture.picker_ownership()?;
    }
    if fixture.options.copy_export_probe {
        fixture.copy_export()?;
    }
    if fixture.options.document_probe {
        fixture.document_probe()?;
    }
    if fixture.options.pdf_output {
        fixture.pdf_output()?;
    }
    Ok(())
}
fn close(fixture: &mut Native) -> Result<()> {
    if (fixture.options.close_probe
        || !fixture.options.sheet_close_outcome.is_empty()
        || !fixture.options.slides_close_outcome.is_empty())
        && fixture.options.app != "writer"
    {
        fixture.dirty_close_probe()?;
    }
    if !fixture.options.sheet_close_outcome.is_empty() {
        fixture.sheet_close()?;
    }
    if !fixture.options.slides_close_outcome.is_empty() {
        fixture.slides_close()?;
    }
    Ok(())
}
