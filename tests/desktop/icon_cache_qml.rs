//! Pixel parity and fallbacks for the build-time reference icon cache.
mod private_qml_root;
use std::{fs, path::{Path,PathBuf}, process::{Command,Stdio}, thread, time::{Duration,Instant}};
use std::os::unix::{fs::PermissionsExt,process::CommandExt};
unsafe extern "C" {fn kill(pid:i32,signal:i32)->i32;}
fn svgs(dir:&Path,files:&mut Vec<PathBuf>) {
    for item in fs::read_dir(dir).unwrap() {
        let path=item.unwrap().path();
        if path.is_dir(){svgs(&path,files)} else if path.extension().is_some_and(|e|e=="svg"){files.push(path);}
    }
}
fn pixels(path:&Path)->Vec<u8> {
    let result=Command::new("magick").arg(path).args(["-alpha","on","-depth","8","rgba:-"]).output().unwrap();
    assert!(result.status.success(),"PNG decode: {}",String::from_utf8_lossy(&result.stderr));
    assert_eq!(result.stdout.len(),192*192*4,"Icon dimensions changed");
    result.stdout
}
#[test]
fn cached_icons_preserve_pixels_dates_and_fallbacks() {
    let assets=PathBuf::from(std::env::var("LUMEN_TEST_ASSETS").expect("Packaged assets are required"));
    let root=private_qml_root::create().unwrap();
    for name in ["runtime","home","config","cache","data","state","fallback","fallback/icons","fallback/reference-icons","raw","raw/reference-icons"] {
        let path=root.join(name);fs::create_dir_all(&path).unwrap();fs::set_permissions(path,fs::Permissions::from_mode(0o700)).unwrap();
    }
    for file in ["AppIcon.qml","Theme.qml","ConfigValues.js","MenuVisibilityPolicy.js","icons/application.svg"] {
        fs::copy(assets.join("shell").join(file),root.join("fallback").join(file)).unwrap();
    }
    fs::write(root.join("fallback/qmldir"),"singleton Theme 1.0 Theme.qml\nAppIcon 1.0 AppIcon.qml\n").unwrap();
    let mut files=Vec::new();let reference=assets.join("shell/reference-icons");svgs(&reference,&mut files);files.sort();
    assert!(files.len()>20,"The complete icon set must be exercised");
    let mut jobs=Vec::new();
    for source in &files {
        let relative=source.strip_prefix(&reference).unwrap();let raw=root.join("raw/reference-icons").join(relative);
        fs::create_dir_all(raw.parent().unwrap()).unwrap();fs::copy(source,&raw).unwrap();
        assert!(PathBuf::from(format!("{}.png",source.display())).is_file(),"Missing raster: {}",source.display());
        jobs.push(format!("{{cache:{:?},raw:{:?}}}",format!("file:{}",source.display()),format!("file:{}",raw.display())));
    }
    let fallback=root.join("fallback/reference-icons");
    for name in ["missing-cache.svg","corrupt-cache.svg","valid-cache.svg"] {fs::copy(&files[0],fallback.join(name)).unwrap();}
    fs::write(fallback.join("corrupt-cache.svg.png"),"not a PNG").unwrap();
    fs::copy(format!("{}.png",files[0].display()),fallback.join("valid-cache.svg.png")).unwrap();
    fs::write(fallback.join("calendar.svg"),"not an SVG").unwrap();
    fs::write(fallback.join("fonted.svg"),r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 192 192"><text x="10" y="80">Runtime font</text></svg>"##).unwrap();
    let mut cache_names=files.iter().map(|file|file.strip_prefix(&reference).unwrap().to_str().unwrap().to_owned()).collect::<Vec<_>>();
    cache_names.extend(["missing-cache.svg","corrupt-cache.svg","valid-cache.svg"].map(str::to_owned));
    let cache_json=format!("[{}]",cache_names.iter().map(|name|format!("{name:?}")).collect::<Vec<_>>().join(","));
    let fixture=include_str!("icon_cache_fixture.qml")
        .replace("LUMEN_ASSETS",&format!("file:{}/shell",assets.display()))
        .replace("FALLBACK_ASSETS",&format!("file:{}/fallback",root.display()))
        .replace("CALENDAR_SOURCE",&format!("file:{}/calendar.svg",reference.display()))
        .replace("JOBS",&format!("[{}]",jobs.join(",")))
        .replace("OUTPUT",root.to_str().unwrap());
    fs::write(root.join("shell.qml"),fixture).unwrap();
    let mut child=Command::new("quickshell").args(["--no-duplicate","--path",root.to_str().unwrap()]).process_group(0)
        .env("HOME",root.join("home")).env("XDG_RUNTIME_DIR",root.join("runtime"))
        .env("XDG_CONFIG_HOME",root.join("config")).env("XDG_CACHE_HOME",root.join("cache"))
        .env("XDG_DATA_HOME",root.join("data")).env("XDG_STATE_HOME",root.join("state"))
        .env("DBUS_SYSTEM_BUS_ADDRESS",format!("unix:path={}/no-system",root.display()))
        .env("QT_QPA_PLATFORM","offscreen").env("QT_QPA_PLATFORMTHEME","").env("QT_QUICK_BACKEND","software")
        .env("QT_ACCESSIBILITY","0").env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON","0").env("NO_AT_BRIDGE","1").env("GTK_A11Y","none")
        .env("PIPEWIRE_REMOTE","absent").env("PULSE_SERVER",format!("unix:{}/absent",root.display())).env("LUMEN_REFERENCE_ICON_CACHE",cache_json)
        .env_remove("WAYLAND_DISPLAY").env_remove("DISPLAY").env_remove("SWAYSOCK").env_remove("AT_SPI_BUS_ADDRESS")
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let start=Instant::now();
    while child.try_wait().unwrap().is_none() && start.elapsed()<Duration::from_secs(30){thread::sleep(Duration::from_millis(20));}
    unsafe{kill(-(child.id() as i32),9);}
    let output=child.wait_with_output().unwrap();
    let log=format!("{}\n{}",String::from_utf8_lossy(&output.stdout),String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success() && log.contains(&format!("ICON_CACHE_PASS {}",files.len())) && !["ICON_CACHE_FAIL","TypeError:","ReferenceError:"].iter().any(|marker|log.contains(marker)),"{log}\nArtifacts: {}",root.display());
    for index in 0..files.len() {
        let raw=pixels(&root.join(format!("raw-{index}.png")));let cache=pixels(&root.join(format!("cache-{index}.png")));
        for (a,b) in raw.chunks_exact(4).zip(cache.chunks_exact(4)) {
            assert!(a[3].abs_diff(b[3])<=1,"Alpha changed: {}",files[index].display());
            for channel in 0..3 {
                let left=u16::from(a[channel])*u16::from(a[3])/255;let right=u16::from(b[channel])*u16::from(b[3])/255;
                assert!(left.abs_diff(right)<=2,"Icon pixels changed: {} (artifacts {})",files[index].display(),root.display());
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}
