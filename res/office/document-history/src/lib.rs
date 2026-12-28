//! Bounded, descriptor-anchored local snapshots with explicit archive protection.
use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use argon2::{Algorithm, Argon2, Params, Version as KdfVersion};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use zeroize::Zeroizing;
#[path = "../../atomic_output.rs"]
mod atomic;
mod capture;
mod storage;
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_VERSIONS: usize = 20;
const MAGIC: &[u8] = b"LUMENHST1";
static NEXT: AtomicU64 = AtomicU64::new(0);
/// Transient archive credential: never serialized and redacted in diagnostics.
#[derive(Clone, Default)]
pub struct Password(Zeroizing<String>);
impl Password {
    pub fn new(value: impl Into<String>) -> Self {
        Self(Zeroizing::new(value.into()))
    }
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
    pub fn as_mut_string(&mut self) -> &mut String {
        &mut self.0
    }
}
impl std::fmt::Debug for Password {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}
type Result<T> = std::result::Result<T, String>;
fn err(error: impl std::fmt::Display) -> String {
    format!("Document history: {error}")
}
#[derive(Clone, Serialize, Deserialize)]
struct Snapshot {
    id: String,
    label: String,
    date: String,
    summary: String,
    document: Value,
}
#[derive(Clone, Serialize, Deserialize)]
struct Archive {
    schema: u32,
    provider: String,
    document: String,
    versions: Vec<Snapshot>,
}
pub struct Store {
    path: PathBuf,
    directory: File,
    _lock: File,
    output: atomic::CapturedOutput,
    archive: Archive,
    key: Option<Zeroizing<String>>,
    protected: bool,
}
fn private(info: &fs::Metadata) -> Result<()> {
    let uid = fs::metadata("/proc/self").map_err(err)?.uid();
    if info.uid() != uid || info.mode() & 0o077 != 0 {
        return Err(err("history must be owned by this user and private"));
    }
    Ok(())
}
fn derive(password: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let params = Params::new(19456, 2, 1, Some(32)).map_err(err)?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, KdfVersion::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(err)?;
    Ok(key)
}
fn encode(plain: &[u8], password: Option<&str>) -> Result<Vec<u8>> {
    let Some(password) = password else {
        return Ok(plain.to_vec());
    };
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    OsRng.try_fill_bytes(&mut salt).map_err(err)?;
    OsRng.try_fill_bytes(&mut nonce).map_err(err)?;
    let key = derive(password, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(err)?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plain,
                aad: MAGIC,
            },
        )
        .map_err(|_| err("archive encryption failed"))?;
    Ok([MAGIC, &salt, &nonce, &ciphertext].concat())
}
fn decode(bytes: Vec<u8>, password: Option<&str>) -> Result<(Zeroizing<Vec<u8>>, bool)> {
    if !bytes.starts_with(MAGIC) {
        return Ok((Zeroizing::new(bytes), false));
    }
    let password = password
        .filter(|key| !key.is_empty())
        .ok_or_else(|| err("protected archive needs its history password"))?;
    let offset = MAGIC.len();
    if bytes.len() < offset + 16 + 12 + 16 {
        return Err(err("protected archive is damaged"));
    }
    let key = derive(password, &bytes[offset..offset + 16])?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(err)?;
    let plain = cipher
        .decrypt(
            Nonce::from_slice(&bytes[offset + 16..offset + 28]),
            Payload {
                msg: &bytes[offset + 28..],
                aad: MAGIC,
            },
        )
        .map_err(|_| err("history password is incorrect or protected archive is damaged"))?;
    Ok((Zeroizing::new(plain), true))
}
impl Store {
    pub fn protected(&self) -> bool {
        self.protected
    }
    pub fn rows(&self) -> Value {
        Value::Array(
            self.archive
                .versions
                .iter()
                .rev()
                .map(|v| json!({"id":v.id,"label":v.label,"date":v.date,"summary":v.summary}))
                .collect(),
        )
    }
    pub fn version(&self, id: &str) -> Result<Value> {
        self.archive
            .versions
            .iter()
            .find(|version| version.id == id)
            .map(|version| version.document.clone())
            .ok_or_else(|| err("the selected version no longer exists"))
    }
}
/// Shared captured-output publication is also available to provider adapters.
pub fn publish_file(path: &Path, bytes: &[u8]) -> Result<()> {
    atomic::write(path, bytes)
}

#[cfg(test)]
mod store_tests;
