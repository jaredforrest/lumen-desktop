//! Sway IPC. A tick is a public wake-up hint, never proof of a lock or release.
use serde::Deserialize;
use serde_json::Value;
use std::io::{self, ErrorKind};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::time::{Instant, timeout, timeout_at};

const SUBSCRIBE: u32 = 2;
const GET_VERSION: u32 = 7;
const TICK: u32 = 0x80000007;
const MAGIC: &[u8; 6] = b"i3-ipc";
const DEADLINE: Duration = Duration::from_secs(1);
const HEALTH_CHECK: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Snapshot {
    version: u8,
    available: bool,
    pub locked: bool,
    pub revision: u64,
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "invalid compositor lock response")
}

fn decode(value: Value) -> io::Result<Snapshot> {
    let snapshot: Snapshot = serde_json::from_value(value).map_err(|_| invalid())?;
    if snapshot.version != 1 || !snapshot.available {
        return Err(invalid());
    }
    Ok(snapshot)
}

async fn request(stream: &mut UnixStream, kind: u32, payload: &[u8]) -> io::Result<()> {
    let mut packet = Vec::from(MAGIC.as_slice());
    packet.extend_from_slice(&(payload.len() as u32).to_ne_bytes());
    packet.extend_from_slice(&kind.to_ne_bytes());
    packet.extend_from_slice(payload);
    stream.write_all(&packet).await
}

async fn read(stream: &mut UnixStream) -> io::Result<(u32, Value)> {
    let first = stream.read_u8().await?;
    read_rest(stream, first).await
}

async fn read_rest(stream: &mut UnixStream, first: u8) -> io::Result<(u32, Value)> {
    let mut magic = [0; 6];
    magic[0] = first;
    stream.read_exact(&mut magic[1..]).await?;
    let mut bytes = [0; 4];
    stream.read_exact(&mut bytes).await?;
    let size = u32::from_ne_bytes(bytes);
    stream.read_exact(&mut bytes).await?;
    let kind = u32::from_ne_bytes(bytes);
    if &magic != MAGIC || size > 1024 * 1024 {
        return Err(invalid());
    }
    let mut payload = vec![0; size as usize];
    stream.read_exact(&mut payload).await?;
    Ok((
        kind,
        serde_json::from_slice(&payload).map_err(|_| invalid())?,
    ))
}

pub struct Feed {
    stream: UnixStream,
    check_at: Instant,
    path: std::path::PathBuf,
    identity: (u64, u64),
}

impl Feed {
    pub async fn open(path: &Path) -> io::Result<(Self, Snapshot)> {
        timeout(DEADLINE, async {
            let file = std::fs::symlink_metadata(path)?;
            let mut stream = UnixStream::connect(path).await?;
            let current = std::fs::symlink_metadata(path)?;
            // SAFETY: geteuid takes no pointers and has no preconditions.
            let uid = unsafe { libc::geteuid() };
            if !file.file_type().is_socket()
                || file.uid() != uid
                || stream.peer_cred()?.uid() != uid
                || (file.dev(), file.ino()) != (current.dev(), current.ino())
            {
                return Err(io::Error::from(ErrorKind::PermissionDenied));
            }
            // Subscribe first. The snapshot and events share one ordered connection.
            request(&mut stream, SUBSCRIBE, br#"["tick","shutdown"]"#).await?;
            let (kind, answer) = read(&mut stream).await?;
            if kind != SUBSCRIBE || answer["success"] != true {
                return Err(invalid());
            }
            let mut feed = Self {
                stream,
                check_at: Instant::now(),
                path: path.to_owned(),
                identity: (file.dev(), file.ino()),
            };
            let initial = feed.snapshot().await?;
            Ok((feed, initial))
        })
        .await?
    }

    async fn snapshot(&mut self) -> io::Result<Snapshot> {
        request(&mut self.stream, GET_VERSION, &[]).await?;
        loop {
            let (kind, mut body) = read(&mut self.stream).await?;
            match kind {
                // A tick queued before the reply is covered by this snapshot.
                TICK => continue,
                GET_VERSION => {
                    // The original peer can outlive replacement of the socket path.
                    let current = std::fs::symlink_metadata(&self.path)?;
                    if (current.dev(), current.ino()) != self.identity {
                        return Err(invalid());
                    }
                    self.check_at = Instant::now() + HEALTH_CHECK;
                    return decode(body["lumen_session_lock"].take());
                }
                _ => return Err(invalid()),
            }
        }
    }

    pub async fn next(&mut self) -> io::Result<Snapshot> {
        // Cancel only the first byte wait, never part of an IPC frame. On a partial
        // frame timeout discard the stream. Unrelated ticks cannot defer health checks.
        while Instant::now() < self.check_at {
            let Ok(first) = timeout_at(self.check_at, self.stream.read_u8()).await else {
                break;
            };
            let (kind, body) = timeout(DEADLINE, read_rest(&mut self.stream, first?)).await??;
            if kind != TICK {
                return Err(invalid());
            }
            if body["payload"] == "lumen-session-lock" {
                break;
            }
        }
        timeout(DEADLINE, self.snapshot()).await?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reject_unsupported_and_incomplete_state() {
        let valid = json!({"available":true,"version":1,"revision":7,"locked":false});
        assert!(!decode(valid.clone()).unwrap().locked);
        for (key, value) in [
            ("available", json!(false)),
            ("version", json!(2)),
            ("revision", json!(-1)),
            ("locked", json!(0)),
            ("revision", Value::Null),
        ] {
            let mut v = valid.clone();
            v[key] = value;
            assert!(decode(v).is_err());
        }
    }

    #[test]
    fn duplicate_tick_cannot_create_a_release() {
        let open = Snapshot {
            version: 1,
            available: true,
            locked: false,
            revision: 0,
        };
        let locked = Snapshot {
            locked: true,
            revision: 1,
            ..open
        };
        let abandoned = Snapshot {
            revision: 2,
            ..locked
        };
        let released = Snapshot {
            revision: 3,
            ..open
        };
        assert_eq!(crate::transitions(open, locked).unwrap(), [true]);
        assert!(crate::transitions(locked, locked).unwrap().is_empty());
        assert!(crate::transitions(locked, abandoned).unwrap().is_empty());
        assert_eq!(crate::transitions(abandoned, released).unwrap(), [false]);
        assert_eq!(crate::transitions(open, released).unwrap(), [true, false]);
        assert!(crate::transitions(locked, open).is_err());
        assert!(
            crate::transitions(
                locked,
                Snapshot {
                    locked: false,
                    ..locked
                }
            )
            .is_err()
        );
    }

    #[tokio::test]
    async fn bound_frame_before_allocation() {
        let (mut tx, mut rx) = UnixStream::pair().unwrap();
        tx.write_all(MAGIC).await.unwrap();
        tx.write_all(&u32::MAX.to_ne_bytes()).await.unwrap();
        tx.write_all(&GET_VERSION.to_ne_bytes()).await.unwrap();
        assert_eq!(
            read(&mut rx).await.unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }
}
