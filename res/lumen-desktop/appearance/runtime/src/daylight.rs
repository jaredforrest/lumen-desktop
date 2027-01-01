use super::{
    DateTime, Datelike, LocalResult, London, NaiveDateTime, PathBuf, TimeZone, Utc, Value, env, fs,
};
pub(super) fn location() -> (chrono_tz::Tz, f64, f64, String) {
    let path = env::var_os("LUMEN_LOCATION_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/var/lib/lumen-location/current.json"));
    let value: Value = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);
    if let (Some(zone), Some(lat), Some(lon)) = (
        value["timezone"]
            .as_str()
            .and_then(|s| s.parse::<chrono_tz::Tz>().ok()),
        value["latitude"].as_f64(),
        value["longitude"].as_f64(),
    ) {
        if lat.is_finite()
            && lon.is_finite()
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon)
        {
            return (
                zone,
                lat,
                lon,
                value["city"]
                    .as_str()
                    .unwrap_or("Current location")
                    .to_owned(),
            );
        }
    }
    (London, 51.5074, -0.1278, "London (fallback)".into())
}

pub(super) fn parsed_time(
    value: Option<&str>,
    zone: chrono_tz::Tz,
) -> Result<DateTime<chrono_tz::Tz>, String> {
    let Some(value) = value else {
        return Ok(Utc::now().with_timezone(&zone));
    };
    if let Ok(date) = DateTime::parse_from_rfc3339(value) {
        return Ok(date.with_timezone(&zone));
    }
    let naive = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f")
        .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M"))
        .map_err(|e| format!("Invalid date: {e}"))?;
    match zone.from_local_datetime(&naive) {
        LocalResult::Single(date) | LocalResult::Ambiguous(date, _) => Ok(date),
        LocalResult::None => Err("Date is outside local time".into()),
    }
}

fn solar_minutes(day: u32, latitude: f64, longitude: f64) -> (f64, f64, f64) {
    // NOAA equation of time and apparent solar altitude at 0.833 degrees.
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (day as f64 - 1.0);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let latitude = latitude.to_radians();
    let cosine = (90.833_f64.to_radians().cos() / (latitude.cos() * decl.cos()))
        - latitude.tan() * decl.tan();
    let hour_angle = cosine.clamp(-1.0, 1.0).acos().to_degrees();
    let noon = 720.0 - 4.0 * longitude - eqtime;
    (noon - 4.0 * hour_angle, noon + 4.0 * hour_angle, cosine)
}

pub(super) fn solar(
    now: DateTime<chrono_tz::Tz>,
    latitude: f64,
    longitude: f64,
) -> (String, String, String) {
    let date = now.date_naive();
    let midnight = date.and_time(chrono::NaiveTime::MIN).and_utc();
    let (rise_min, set_min, cosine) = solar_minutes(date.ordinal(), latitude, longitude);
    if !(-1.0..=1.0).contains(&cosine) {
        return (
            if cosine < -1.0 { "light" } else { "dark" }.into(),
            String::new(),
            String::new(),
        );
    }
    let rise = midnight + chrono::Duration::seconds((rise_min * 60.0).round() as i64);
    let set = midnight + chrono::Duration::seconds((set_min * 60.0).round() as i64);
    let mode = if now.with_timezone(&Utc) >= rise && now.with_timezone(&Utc) < set {
        "light"
    } else {
        "dark"
    };
    (
        mode.into(),
        rise.with_timezone(&now.timezone()).to_rfc3339(),
        set.with_timezone(&now.timezone()).to_rfc3339(),
    )
}
