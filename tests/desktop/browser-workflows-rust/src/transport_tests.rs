use super::*;
use serde_json::json;
use sha2::Digest;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::fd::{FromRawFd, IntoRawFd};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;
#[test]
fn one_action_does_not_close_capability() {
    let mut inventory =
        capabilities::Inventory::new(json!({"product":"synthetic version"})).unwrap();
    inventory
        .record(
            "APP-BROWSE-01",
            "new_tab",
            "verified_compatible",
            json!({"capture":"synthetic"}),
            "",
        )
        .unwrap();
    let row = &inventory.snapshot()[0];
    assert_eq!(row["status"], "unassessed");
    assert_eq!(row["supported_actions"], json!(["new_tab"]));
    assert!(
        row["remaining_actions"]
            .as_array()
            .unwrap()
            .contains(&json!("close_tab"))
    );
    assert!(
        inventory
            .record(
                "APP-BROWSE-01",
                "new_tab",
                "verified_compatible",
                json!({"capture":"replacement"}),
                ""
            )
            .is_err()
    );
}
#[test]
fn download_observer_is_read_only() {
    let temp = tempfile::tempdir().unwrap();
    let profile = temp.path().join("Literal # é");
    let default = profile.join("Default");
    fs::create_dir_all(&default).unwrap();
    let path = default.join("History");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE downloads (id INTEGER,guid TEXT,current_path TEXT,target_path \
            TEXT,received_bytes INTEGER,total_bytes INTEGER,state INTEGER,interrupt_reason INTEGER);").unwrap();
        conn.execute(
            "INSERT INTO downloads VALUES (1,?1,?2,?3,12,24,0,0)",
            rusqlite::params![
                "synthetic-guid",
                b"/synthetic/partial",
                b"/synthetic/complete"
            ],
        )
        .unwrap();
    }
    let before = fs::read(&path).unwrap();
    let rows = profile::download_rows(&profile).unwrap();
    assert_eq!(rows[0]["state"], 0);
    assert_eq!(rows[0]["target_path"], "/synthetic/complete");
    assert_eq!(fs::read(&path).unwrap(), before);
}
fn get(origin: &str, path: &str) -> Vec<u8> {
    let address = origin.strip_prefix("http://").unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .unwrap();
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).unwrap();
    let i = bytes.windows(4).position(|v| v == b"\r\n\r\n").unwrap() + 4;
    bytes[i..].to_vec()
}
#[test]
fn gated_loopback_download_has_exact_bytes() {
    let mut server = server::FixtureServer::start().unwrap();
    assert!(
        get(server.origin(), "/")
            .windows(21)
            .any(|v| v == b"Disposable local page")
    );
    let origin = server.origin().to_string();
    let worker = thread::spawn(move || get(&origin, "/download/fixed"));
    let end = std::time::Instant::now() + Duration::from_secs(2);
    while server.snapshot().first().is_none_or(|v| v["sent"] != 65536)
        && std::time::Instant::now() < end
    {
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(server.snapshot()[0]["complete"], false);
    server.gate("fixed").unwrap().open();
    let bytes = worker.join().unwrap();
    assert_eq!(bytes.len(), server::payload().len());
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(&bytes)),
        server::digest()
    );
    server.close();
}
#[test]
fn fragmented_frames_and_events() {
    let (client_writer, mut peer_reader) = UnixStream::pair().unwrap();
    let (mut peer_writer, client_reader) = UnixStream::pair().unwrap();
    let read = unsafe { File::from_raw_fd(client_reader.into_raw_fd()) };
    let write = unsafe { File::from_raw_fd(client_writer.into_raw_fd()) };
    let worker = thread::spawn(move || {
        let mut bytes = Vec::new();
        loop {
            let mut one = [0];
            peer_reader.read_exact(&mut one).unwrap();
            if one[0] == 0 {
                break;
            }
            bytes.push(one[0]);
        }
        let request: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let event = serde_json::to_vec(
            &json!({"method":"Fixture.observed","params":{"method":request["method"]}}),
        )
        .unwrap();
        let response = serde_json::to_vec(
            &json!({"id":request["id"],"result":{"observed":request["params"]}}),
        )
        .unwrap();
        for bytes in [event, response] {
            for chunk in bytes.chunks(3) {
                peer_writer.write_all(chunk).unwrap();
            }
            peer_writer.write_all(&[0]).unwrap();
        }
    });
    let mut frames = protocol::Frames::new(read, write);
    let result = frames
        .request(
            "Fixture.inspect",
            json!({"value":"literal é"}),
            None,
            Duration::from_secs(2),
        )
        .unwrap();
    assert_eq!(result, json!({"observed":{"value":"literal é"}}));
    assert_eq!(frames.events[0]["params"]["method"], "Fixture.inspect");
    worker.join().unwrap();
}
