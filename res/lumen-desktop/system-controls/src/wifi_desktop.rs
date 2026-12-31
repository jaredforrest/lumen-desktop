//! Desktop owns enrollment and transfers. Joining a network never queries the vault.
use super::{Result, Value, json};

pub fn status() -> Value {
    json!({"state":"desktop","executable":env!("LUMEN_DESKTOP_VAULT"),
            "message":"Select a Wi-Fi login in Bitwarden and choose Manage Wi-Fi in Lumen."})
}

pub fn credential(_: &str, _: &str) -> Result<Option<String>> {
    Ok(None)
}

pub fn schedule() {}

pub fn sync() -> Result<Value> {
    Err("Use Bitwarden Desktop to manage Wi-Fi passwords".into())
}

pub use sync as login;
pub use sync as unlock;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_has_no_background_or_legacy_vault_actions() {
        assert_eq!(status()["state"], "desktop");
        assert_eq!(credential("Garden", "WPA2").unwrap(), None);
        schedule();
        assert!(login().is_err() && unlock().is_err() && sync().is_err());
    }
}
