use super::*;

pub(super) fn calendar_helper() -> Result<()> {
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line)?;
    require(
        request["action"] == "list" || request["action"] == "load",
        "Synthetic calendar is read only",
    )?;
    println!(
        "{}",
        json!({
            "configured":false,"events":[],"monthEvents":[],"days":[],"total":0,
            "providers":[],"month":request["month"],"date":request["selectedDate"]
        })
    );
    Ok(())
}
pub(super) fn notification_helper() -> Result<()> {
    let transport = env::args().last().unwrap_or_default();
    let row = json!({
        "id":1,"app":"Synthetic application","desktop":"fixture",
        "summary":"A long notification heading remains available with enlarged interface text",
        "body":"A private synthetic notification body with several lines of explanatory detail.",
        "timestamp":0,"actions":[{"id":"default","label":"Open synthetic notification"}],
        "icon":"","image":"","transient":false,"banner":false,"unread":false,"urgency":1
    });
    let response = json!({
        "transport":transport,"instance":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "revision":1,"ready":true,"rows":[row],"dnd":false,"previewsVisible":true,
        "focus":{"profiles":[],"active":"","name":"","until":0,"scheduled":false}
    });
    println!("{}", response);
    std::io::stdout().flush()?;
    for line in std::io::stdin().lock().lines() {
        line?;
    }
    Ok(())
}
pub(super) fn name_owned(connection: &Connection, name: &str) -> Result<bool> {
    let bus = Proxy::new(
        connection,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )?;
    Ok(bus.call("NameHasOwner", &(name,))?)
}
pub(super) fn add_media_player(connection: &Connection, name: &str, playing: bool) -> Result<()> {
    let control = Proxy::new(
        connection,
        "org.lumen.MediaFixture",
        "/org/lumen/MediaFixture",
        "org.lumen.MediaFixture",
    )?;
    let config = json!({
        "name":name,"identity":format!("Synthetic {name}"),
        "properties":{"PlaybackStatus":if playing {"Playing"} else {"Paused"},
            "Metadata":{"mpris:trackid":format!("/fixture/{name}"),"mpris:length":180000000,
                "xesam:title":"An extended synthetic track title for enlarged media controls",
                "xesam:artist":["An extended synthetic artist name"]}}
    });
    control.call::<_, _, ()>("Add", &(serde_json::to_string(&config)?,))?;
    Ok(())
}
pub(super) fn screenshot_variation(path: &Path) -> Result<f64> {
    let mut decoder = png::Decoder::new(File::open(path)?);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut bytes)?;
    let channels = match frame.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => return Err(fail(format!("Unsupported screenshot type: {other:?}"))),
    };
    let count = (frame.width * frame.height) as f64;
    let mut sum = [0.; 3];
    let mut square = [0.; 3];
    for pixel in bytes[..frame.buffer_size()].chunks_exact(channels) {
        for channel in 0..3 {
            let value = pixel[channel] as f64;
            sum[channel] += value;
            square[channel] += value * value;
        }
    }
    Ok((0..3)
        .map(|channel| {
            let mean = sum[channel] / count;
            (square[channel] / count - mean * mean).max(0.).sqrt()
        })
        .fold(0., f64::max))
}
