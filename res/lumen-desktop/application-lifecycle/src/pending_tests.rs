use super::*;
use std::os::unix::{fs::PermissionsExt, net::UnixListener};

struct Directory(PathBuf);
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Peer(libc::pid_t);
impl Peer {
    fn new() -> Self {
        // SAFETY: Only pause and _exit run on the child path after fork.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            // No allocation, Rust destructors or exec transition in the child.
            // SAFETY: Both calls are async-signal-safe and _exit bypasses Rust cleanup.
            unsafe {
                libc::pause();
                libc::_exit(0)
            };
        }
        Self(pid)
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        // This is our unreaped child; no other path waits on this PID.
        // SAFETY: The peer remains our unreaped child until the wait below.
        unsafe { libc::kill(self.0, libc::SIGKILL) };
        loop {
            // SAFETY: A null status discards the status of this specific peer child.
            let result = unsafe { libc::waitpid(self.0, std::ptr::null_mut(), 0) };
            if result == self.0
                || result < 0
                    && std::io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD)
            {
                break;
            }
            if result < 0
                && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
            {
                break;
            }
        }
    }
}

#[test]
fn ordered_batch_preserves_focus_and_aba_without_intermediate_durable_publication() {
    let directory =
        Directory(std::env::temp_dir().join(format!("lumen-pending-batch-{}", std::process::id())));
    fs::create_dir(&directory.0).unwrap();
    fs::set_permissions(&directory.0, fs::Permissions::from_mode(0o700)).unwrap();
    let path = directory.0.join("compositor.sock");
    let _listener = UnixListener::bind(&path).unwrap();
    let identity = epoch(&path).unwrap();
    let peers = [Peer::new(), Peer::new(), Peer::new()];
    let nodes=peers.iter().enumerate().map(|(i,peer)|json!({"id":10+i,"pid":peer.0,"app_id":format!("app{i}"),
                "shell":"xdg_shell","window":null,"foreign_toplevel_identifier":format!("surface-{i}"),"focused":i==2,
                "lumen_relationships":{"version":1,"parent_supported":true,"parent":null,"modal":null},
                "lumen_state":{"version":1,"hidden":false,"minimised":false,"restore_workspace":"one"}}))
        .collect::<Vec<_>>();
    let mut lifecycle = Lifecycle::default();
    lifecycle.refresh(&identity, &nodes);
    let before = lifecycle.native_observation().unwrap()["inventoryWitness"].clone();
    let session = SessionEnd::new(std::process::id());
    let protocol = Cooperative;
    let store = Some(observation_store(&directory, &identity));
    let journal = store
        .as_ref()
        .unwrap()
        .directory
        .join(format!("{identity}.json"));
    let (events, mut writer) = UnixStream::pair().unwrap();
    let (query, server) = send_batch(&nodes, &mut writer);
    let mut state = Monitor {
        lifecycle,
        session,
        protocol,
        store,
        last: None,
    };
    let mut live = Compositor {
        events,
        nodes: nodes.clone(),
        query,
        path,
        identity,
    };
    assert_eq!(state.pending(&mut live).unwrap(), Some(true));
    server.join().unwrap();
    assert_eq!(
        state.lifecycle.activation_history.order(),
        ["app2", "app1", "app0"]
    );
    assert!(
        state.lifecycle.require_inventory(&before).is_err(),
        "Observed same-final-state ABA retained old authority"
    );
    assert!(
        !journal.exists(),
        "Event sampling performed intermediate durable publication"
    );
    verify_journal(&mut state, &journal);
}
fn send_batch(
    nodes: &[Value],
    writer: &mut UnixStream,
) -> (UnixStream, std::thread::JoinHandle<()>) {
    // The same final tree hides this new/close ABA; both events must invalidate.
    let mut batch = vec![
        json!({"change":"new","container":nodes[0]}),
        json!({"change":"close","container":nodes[0]}),
    ];
    for node in nodes {
        let mut focused = node.clone();
        focused["focused"] = json!(true);
        batch.push(json!({"change":"focus","container":focused}));
    }
    for event in &batch {
        send(writer, 0x8000_0003, &event.to_string()).unwrap();
    }
    let count = batch.len();
    let (query, mut server) = UnixStream::pair().unwrap();
    server
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let tree = json!({"id":1,"type":"root","nodes":[{"id":2,"type":"workspace","name":"one","nodes":nodes}],
            "floating_nodes":[]});
    let server = std::thread::spawn(move || {
        for _ in 0..count {
            let mut header = [0; 14];
            server.read_exact(&mut header).unwrap();
            assert_eq!(&header[..6], b"i3-ipc");
            assert_eq!(u32::from_le_bytes(header[6..10].try_into().unwrap()), 0);
            assert_eq!(u32::from_le_bytes(header[10..].try_into().unwrap()), 4);
            send(&mut server, 4, &tree.to_string()).unwrap();
        }
    });
    (query, server)
}
fn verify_journal(state: &mut Monitor, journal: &PathBuf) {
    state.emit(true, "", None);
    assert!(journal.is_file());
    assert!(state.last.is_some());
    let recovered = state.store.as_mut().unwrap().load_state();
    assert_eq!(recovered.history.order(), ["app2", "app1", "app0"]);
    assert_eq!(
        recovered
            .windows
            .value()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["conId"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![12, 11, 10]
    );
}
fn observation_store(directory: &Directory, identity: &str) -> ObservationStore {
    ObservationStore::new(
        &directory.0,
        &identity,
        "01234567-89ab-cdef-0123-456789abcdef",
    )
    .unwrap()
}
