use super::*;

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    #[zbus(property)]
    fn playback_status(&self) -> String {
        self.0.text("PlaybackStatus")
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        self.0.real("Rate")
    }
    #[zbus(property)]
    fn position(&self) -> i64 {
        self.0.integer("Position")
    }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        self.0.real("MinimumRate")
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        self.0.real("MaximumRate")
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.0.boolean("CanGoNext")
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.0.boolean("CanGoPrevious")
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.0.boolean("CanPlay")
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.0.boolean("CanPause")
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.0.boolean("CanSeek")
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        self.0.boolean("CanControl")
    }
    #[zbus(property)]
    fn volume(&self) -> zbus::fdo::Result<f64> {
        self.0
            .get("Volume")
            .as_f64()
            .ok_or(zbus::fdo::Error::UnknownProperty("Volume".into()))
    }
    #[zbus(property)]
    fn set_volume(&self, value: f64) {
        self.0.record("Set", vec![json!("Volume"), json!(value)]);
        self.0
            .configure(&json!({"Volume":value}).as_object().unwrap().clone());
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        metadata(&self.0.get("Metadata")).unwrap()
    }
    async fn play(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.0.record("Play", vec![]);
        self.0.configure(
            &json!({"PlaybackStatus":"Playing"})
                .as_object()
                .unwrap()
                .clone(),
        );
        self.playback_status_changed(&emitter).await.map_err(failed)
    }
    async fn pause(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.0.record("Pause", vec![]);
        self.0.configure(
            &json!({"PlaybackStatus":"Paused"})
                .as_object()
                .unwrap()
                .clone(),
        );
        self.playback_status_changed(&emitter).await.map_err(failed)
    }
    async fn play_pause(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.0.record("PlayPause", vec![]);
        let next = if self.0.text("PlaybackStatus") == "Playing" {
            "Paused"
        } else {
            "Playing"
        };
        self.0
            .configure(&json!({"PlaybackStatus":next}).as_object().unwrap().clone());
        self.playback_status_changed(&emitter).await.map_err(failed)
    }
    fn next(&self) {
        self.0.record("Next", vec![]);
    }
    fn previous(&self) {
        self.0.record("Previous", vec![]);
    }
    async fn set_position(
        &self,
        track: ObjectPath<'_>,
        position: i64,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        self.0
            .record("SetPosition", vec![json!(track.as_str()), json!(position)]);
        self.0
            .configure(&json!({"Position":position}).as_object().unwrap().clone());
        Self::seeked(&emitter, position).await.map_err(failed)
    }
    fn seek(&self, offset: i64) {
        self.0.record("Seek", vec![json!(offset)]);
    }
    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;
}
