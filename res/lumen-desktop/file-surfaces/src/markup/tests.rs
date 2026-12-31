use super::*;
#[test]
fn recipe_bounds_and_pixels() {
    let strokes =
        json!([{"tool":"pen","color":"#ff0000","width":0.025,"points":[[0.1,0.5],[0.9,0.5]]}]);
    let parsed = recipe(&strokes).unwrap();
    let plan = plan(&parsed, (100, 80)).unwrap();
    let mut image = RgbaImage::new(100, 80);
    draw(&mut image, &plan, &AtomicBool::new(false)).unwrap();
    assert_eq!(image.get_pixel(50, 40), &Rgba([255, 0, 0, 255]));
    assert!(recipe(&json!([])).is_err());
    assert!(
        recipe(&json!([{"tool":"pen","color":"#ff0000","width":true,"points":[[0,0],[1,1]]}]))
            .is_err()
    );
    assert!(recipe(&json!([{"tool":"rectangle","color":"#000000","width":0.01,"points":[[0,0],[1,1],[0.5,0.5]]}]))
            .is_err());
}
#[test]
fn export_writes_only_a_new_png_and_cleans_temporary_files() {
    let root = tempfile::tempdir().unwrap();
    let original = root.path().join("original.png");
    RgbaImage::from_pixel(100, 80, Rgba([255, 255, 255, 255]))
        .save(&original)
        .unwrap();
    let before = fs::read(&original).unwrap();
    let strokes =
        json!([{"tool":"pen","color":"#ff0000","width":0.025,"points":[[0.1,0.5],[0.9,0.5]]}]);
    let request = json!({"destination":root.path().join("copy.png"),"strokes":strokes});
    let cancel = AtomicBool::new(false);
    let saved = save(&original, &original, &request, &cancel, &|| Ok(())).unwrap();
    assert_eq!(saved["saved"], true);
    assert_eq!(fs::read(&original).unwrap(), before);
    assert_eq!(
        image::open(root.path().join("copy.png"))
            .unwrap()
            .to_rgba8()
            .get_pixel(50, 40),
        &Rgba([255, 0, 0, 255])
    );
    assert!(root.path().read_dir().unwrap().flatten().all(|entry| {
        !entry
            .file_name()
            .to_string_lossy()
            .starts_with(".lumen-markup-")
    }));
    assert_eq!(
        save(&original, &original, &request, &cancel, &|| Ok(()))
            .unwrap_err()
            .reason,
        "target_exists"
    );
    let mut same = request.clone();
    same["destination"] = json!(original);
    assert_eq!(
        save(&original, &original, &same, &cancel, &|| Ok(()))
            .unwrap_err()
            .reason,
        "target_exists"
    );
}
#[test]
fn cancellation_and_parent_retarget_never_publish() {
    let root = tempfile::tempdir().unwrap();
    let original = root.path().join("original.png");
    RgbaImage::from_pixel(20, 20, Rgba([255, 255, 255, 255]))
        .save(&original)
        .unwrap();
    let first = root.path().join("first");
    let second = root.path().join("second");
    fs::create_dir(&first).unwrap();
    fs::create_dir(&second).unwrap();
    let alias = root.path().join("alias");
    std::os::unix::fs::symlink(&first, &alias).unwrap();
    let request = json!({"destination":alias.join("copy.png"),
            "strokes":[{"tool":"rectangle","color":"#0000ff","width":0.02,"points":[[0.2,0.2],[0.8,0.8]]}]});
    let cancel = AtomicBool::new(true);
    assert_eq!(
        save(&original, &original, &request, &cancel, &|| Ok(()))
            .unwrap_err()
            .reason,
        "canceled"
    );
    let verify = || {
        if first.read_dir().unwrap().flatten().any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".lumen-markup-")
        }) {
            fs::remove_file(&alias).unwrap();
            std::os::unix::fs::symlink(&second, &alias).unwrap();
        }
        Ok(())
    };
    let error = save(
        &original,
        &original,
        &request,
        &AtomicBool::new(false),
        &verify,
    )
    .unwrap_err();
    assert_eq!(error.reason, "destination_changed");
    assert!(first.read_dir().unwrap().next().is_none());
    assert!(second.read_dir().unwrap().next().is_none());
}
#[test]
fn oriented_jpeg_and_webp_keep_raw_pixels_and_reset_output_orientation() {
    let root = tempfile::tempdir().unwrap();
    let mut pixels = image::RgbImage::from_pixel(80, 40, image::Rgb([255, 255, 255]));
    for y in 0..20 {
        for x in 0..40 {
            pixels.put_pixel(x, y, image::Rgb([255, 0, 0]));
        }
    }
    // TIFF little-endian IFD with one Orientation short value (EXIF tag 274).
    let exif = |orientation: u16| {
        let mut value = vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0,
        ];
        value.extend_from_slice(&orientation.to_le_bytes());
        value.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        value
    };
    for (extension, orientation) in [("jpg", 6_u16), ("webp", 8_u16)] {
        let source = root.path().join(format!("oriented.{extension}"));
        let mut bytes = Vec::new();
        if extension == "jpg" {
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 95);
            encoder.set_exif_metadata(exif(orientation)).unwrap();
            encoder
                .write_image(pixels.as_raw(), 80, 40, image::ColorType::Rgb8.into())
                .unwrap();
        } else {
            let mut encoder = image::codecs::webp::WebPEncoder::new_lossless(&mut bytes);
            encoder.set_exif_metadata(exif(orientation)).unwrap();
            encoder
                .write_image(pixels.as_raw(), 80, 40, image::ColorType::Rgb8.into())
                .unwrap();
        }
        fs::write(&source, &bytes).unwrap();
        let info = describe(&source).unwrap();
        assert_eq!(
            (
                info["width"].as_u64(),
                info["height"].as_u64(),
                info["orientation"].as_u64()
            ),
            (Some(80), Some(40), Some(orientation as u64))
        );
        let target = root.path().join(format!("copy-{extension}.png"));
        let request = json!({"destination":target,"strokes":[{"tool":"rectangle","color":"#0000ff","width":0.02,
                    "points":[[0.5,0.5],[0.9,0.9]]}]});
        save(&source, &source, &request, &AtomicBool::new(false), &|| {
            Ok(())
        })
        .unwrap();
        let result = image::open(&target).unwrap().to_rgba8();
        assert_eq!(result.dimensions(), (80, 40));
        assert!(result.get_pixel(8, 4)[0] > 230);
        assert_eq!(describe(&target).unwrap()["orientation"], 1);
        assert_eq!(fs::read(&source).unwrap(), bytes);
    }
}
