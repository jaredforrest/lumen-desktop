use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
fn svgs(dir: &Path, files: &mut Vec<PathBuf>) {
    for item in fs::read_dir(dir).unwrap() {
        let path = item.unwrap().path();
        if path.is_dir() {
            svgs(&path, files)
        } else if path.extension().is_some_and(|e| e == "svg") {
            files.push(path);
        }
    }
}
fn prepare_dirs(assets: &Path, root: &Path) {
    for name in [
        "runtime",
        "home",
        "config",
        "cache",
        "data",
        "state",
        "fallback",
        "fallback/icons",
        "fallback/reference-icons",
        "raw",
        "raw/reference-icons",
    ] {
        let path = root.join(name);
        fs::create_dir_all(&path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for file in [
        "AppIcon.qml",
        "Theme.qml",
        "ConfigValues.js",
        "MenuVisibilityPolicy.js",
        "icons/application.svg",
    ] {
        fs::copy(
            assets.join("shell").join(file),
            root.join("fallback").join(file),
        )
        .unwrap();
    }
    fs::write(
        root.join("fallback/qmldir"),
        "singleton Theme 1.0 Theme.qml\nAppIcon 1.0 AppIcon.qml\n",
    )
    .unwrap();
}
pub fn prepare(assets: &Path, root: &Path) -> (Vec<PathBuf>, String) {
    prepare_dirs(assets, root);
    let mut files = Vec::new();
    let reference = assets.join("shell/reference-icons");
    svgs(&reference, &mut files);
    files.sort();
    assert!(files.len() > 20, "The complete icon set must be exercised");
    let jobs = render_jobs(root, &reference, &files);
    prepare_fallback(root, &files);
    let mut cache_names = files
        .iter()
        .map(|file| {
            file.strip_prefix(&reference)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    cache_names
        .extend(["missing-cache.svg", "corrupt-cache.svg", "valid-cache.svg"].map(str::to_owned));
    let cache_json = format!(
        "[{}]",
        cache_names
            .iter()
            .map(|name| format!("{name:?}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let fixture = include_str!("icon_cache_fixture.qml")
        .replace("LUMEN_ASSETS", &format!("file:{}/shell", assets.display()))
        .replace(
            "FALLBACK_ASSETS",
            &format!("file:{}/fallback", root.display()),
        )
        .replace(
            "CALENDAR_SOURCE",
            &format!("file:{}/calendar.svg", reference.display()),
        )
        .replace("JOBS", &format!("[{}]", jobs.join(",")))
        .replace("OUTPUT", root.to_str().unwrap());
    fs::write(root.join("shell.qml"), fixture).unwrap();
    (files, cache_json)
}
fn prepare_fallback(root: &Path, files: &[PathBuf]) {
    let fallback = root.join("fallback/reference-icons");
    for name in ["missing-cache.svg", "corrupt-cache.svg", "valid-cache.svg"] {
        fs::copy(&files[0], fallback.join(name)).unwrap();
    }
    fs::write(fallback.join("corrupt-cache.svg.png"), "not a PNG").unwrap();
    fs::copy(
        format!("{}.png", files[0].display()),
        fallback.join("valid-cache.svg.png"),
    )
    .unwrap();
    fs::write(fallback.join("calendar.svg"), "not an SVG").unwrap();
    fs::write(
        fallback.join("fonted.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 192 192\">\
            <text x=\"10\" y=\"80\">Runtime font</text></svg>",
    ).unwrap();
}
fn render_jobs(root: &Path, reference: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut jobs = Vec::new();
    for source in files {
        let relative = source.strip_prefix(reference).unwrap();
        let raw = root.join("raw/reference-icons").join(relative);
        fs::create_dir_all(raw.parent().unwrap()).unwrap();
        fs::copy(source, &raw).unwrap();
        assert!(
            PathBuf::from(format!("{}.png", source.display())).is_file(),
            "Missing raster: {}",
            source.display()
        );
        jobs.push(format!(
            "{{cache:{:?},raw:{:?}}}",
            format!("file:{}", source.display()),
            format!("file:{}", raw.display())
        ));
    }
    jobs
}
