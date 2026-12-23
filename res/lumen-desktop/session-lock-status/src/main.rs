//! Read-only session lock status. No credentials or unlock requests cross this boundary.
mod compositor;

use compositor::{Feed, Snapshot};
use std::io;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::{sleep, timeout};
use zbus::{connection::Builder, object_server::SignalEmitter};

const NAME: &str = "org.freedesktop.ScreenSaver";
const PATH: &str = "/org/freedesktop/ScreenSaver";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone)]
struct Status(Arc<AtomicBool>);

#[zbus::interface(name = "org.freedesktop.ScreenSaver")]
impl Status {
    fn get_active(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    #[zbus(signal)]
    async fn active_changed(emitter: &SignalEmitter<'_>, active: bool) -> zbus::Result<()>;
}

impl Status {
    async fn publish(&self, emitter: &SignalEmitter<'_>, active: bool) -> Result<()> {
        self.0.store(active, Ordering::SeqCst);
        timeout(
            Duration::from_secs(2),
            Self::active_changed(emitter, active),
        )
        .await??;
        Ok(())
    }
}

// Never infer the current state by counting ticks. Revisions also advance when
// an abandoned lock is taken over. A skipped locked interval must still be reported.
fn transitions(old: Snapshot, new: Snapshot) -> io::Result<&'static [bool]> {
    if new.revision < old.revision || (new.revision == old.revision && new.locked != old.locked) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "inconsistent lock revision",
        ));
    }
    Ok(match (old.locked, new.locked) {
        (false, true) => &[true],
        (true, false) => &[false],
        (false, false) if old.revision != new.revision => &[true, false],
        _ => &[],
    })
}

// Drop a broken feed before retrying. A bus failure must leave the process
// instead, so the session manager can establish a new bus connection.
async fn follow(
    (mut feed, mut state): (Feed, Snapshot),
    status: &Status,
    emitter: &SignalEmitter<'_>,
) -> Result<()> {
    while let Ok(next) = feed.next().await {
        let Ok(changes) = transitions(state, next) else {
            break;
        };
        for &active in changes {
            status.publish(emitter, active).await?;
        }
        state = next;
    }
    Ok(())
}

async fn monitor(
    path: PathBuf,
    status: Status,
    emitter: &SignalEmitter<'_>,
    initial: Option<(Feed, Snapshot)>,
) -> Result<()> {
    if let Some((feed, state)) = initial {
        // Existing subscribers may have missed a lock while this service restarted.
        if state.locked || state.revision > 0 {
            status.publish(emitter, true).await?;
            if !state.locked {
                status.publish(emitter, false).await?;
            }
        }
        follow((feed, state), &status, emitter).await?;
    }
    loop {
        status.publish(emitter, true).await?;
        eprintln!("Compositor lock state unavailable. Reporting locked.");
        loop {
            sleep(Duration::from_secs(1)).await;
            if let Ok((feed, state)) = Feed::open(&path).await {
                if !state.locked {
                    status.publish(emitter, false).await?;
                }
                follow((feed, state), &status, emitter).await?;
                break;
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let path = PathBuf::from(std::env::var_os("SWAYSOCK").ok_or("missing SWAYSOCK")?);
    if !path.is_absolute() {
        return Err("expected an absolute SWAYSOCK".into());
    }
    let mut terminate = signal(SignalKind::terminate())?;
    let initial = Feed::open(&path).await.ok();
    let active = initial.as_ref().is_none_or(|(_, state)| state.locked);
    let status = Status(Arc::new(AtomicBool::new(active)));
    let bus = Builder::session()?
        .allow_name_replacements(false)
        .replace_existing_names(false)
        .serve_at(PATH, status.clone())?
        .name(NAME)?
        .build()
        .await?;
    let emitter = SignalEmitter::new(&bus, PATH)?;
    tokio::select! {
        result = monitor(path, status.clone(), &emitter, initial) => result,
        _ = bus.closed() => Err("session bus disconnected".into()),
        _ = terminate.recv() => status.publish(&emitter, true).await,
    }
}
