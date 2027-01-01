//! Shared retained-browser fixture mechanics. The browser itself is always supplied explicitly.
pub mod accessibility;
pub mod accessibility_dbus;
pub mod boundary;
pub mod capabilities;
pub mod keyboard;
pub mod native;
pub mod paint;
pub mod portal;
pub mod presentation;
pub mod profile;
pub mod protocol;
mod provider_source;
pub mod server;
pub mod session;
pub mod vault_artifacts;
pub mod vault_https;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub fn fail(message: impl Into<String>) -> Box<dyn std::error::Error + Send + Sync> {
    message.into().into()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod transport_tests;
