use super::*;

#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    async fn identity(&self) -> String {
        loop {
            let ready = self.0.identity_ready.notified();
            if !self.0.identity_held.load(Ordering::Acquire) {
                break;
            }
            ready.await;
        }
        self.0.identity.clone()
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "fixture"
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}
