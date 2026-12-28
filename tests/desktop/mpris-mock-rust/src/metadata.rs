use super::*;

pub(super) fn owned<T>(value: T) -> AppResult<OwnedValue>
where
    T: Into<Value<'static>>,
{
    Ok(OwnedValue::try_from(value.into())?)
}
pub(super) fn metadata(source: &Json) -> AppResult<HashMap<String, OwnedValue>> {
    let mut output = HashMap::new();
    for (key, value) in source.as_object().ok_or("Metadata is not an object")? {
        let wire = match key.as_str() {
            "mpris:trackid" => OwnedValue::from(ObjectPath::try_from(
                value.as_str().ok_or("Track ID is not a path")?,
            )?),
            "mpris:length" => {
                OwnedValue::from(value.as_i64().ok_or("Track length is not an integer")?)
            }
            "xesam:artist" => owned(
                value
                    .as_array()
                    .ok_or("Artists are not an array")?
                    .iter()
                    .map(|item| item.as_str().unwrap_or("").to_owned())
                    .collect::<Vec<_>>(),
            )?,
            _ => owned(value.as_str().ok_or("Metadata string missing")?.to_owned())?,
        };
        output.insert(key.clone(), wire);
    }
    Ok(output)
}
pub(super) fn default_properties() -> Map<String, Json> {
    json!({
        "PlaybackStatus":"Paused","Rate":1.0,"Position":0,
        "MinimumRate":1.0,"MaximumRate":1.0,
        "CanGoNext":true,"CanGoPrevious":true,"CanPlay":true,
        "CanPause":true,"CanSeek":true,"CanControl":true,"Volume":0.5,
        "Metadata":{"mpris:trackid":"/fixture/track1","mpris:length":180000000,
            "xesam:title":"Synthetic title","xesam:artist":["Synthetic artist"]}
    })
    .as_object()
    .unwrap()
    .clone()
}
