//! Read-only security facts. Missing evidence never becomes an enabled badge.
use serde_json::{Value, json};
use std::{env, path::Path};
mod biometrics;
mod storage;
use biometrics::biometric_status;
use storage::{command_json, encryption_status_with, secure_boot_status};

#[tokio::main]
async fn main() {
    let directory =
        env::var("LUMEN_EFIVARS_DIR").unwrap_or_else(|_| "/sys/firmware/efi/efivars".into());
    println!(
        "{}",
        json!({
            "encryption": encryption_status_with(command_json),
            "secureBoot": secure_boot_status(Path::new(&directory)),
            "biometrics": biometric_status().await,
        })
    );
}

#[cfg(test)]
mod tests {
    use super::biometrics::{biometric_discover_with, reported_devices};
    use super::storage::{EFI_GUID, encrypted};
    use super::*;
    use std::fs;
    use std::process::Command;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };
    #[derive(Clone)]
    struct Reader {
        present: Arc<AtomicBool>,
        calls: Arc<AtomicUsize>,
    }
    #[zbus::interface(name = "net.reactivated.Fprint.Manager")]
    impl Reader {
        fn get_devices(&self) -> Vec<zbus::zvariant::OwnedObjectPath> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.present.load(Ordering::SeqCst) {
                vec![
                    zbus::zvariant::OwnedObjectPath::try_from("/net/reactivated/Fprint/Device/0")
                        .unwrap(),
                ]
            } else {
                Vec::new()
            }
        }
    }
    #[test]
    fn private_reader_bus_only_queries_devices() {
        if env::var_os("LUMEN_PRIVACY_BUS_CHILD").is_none() {
            let mut runner = Command::new("dbus-run-session");
            if let Ok(config) = env::var("LUMEN_PRIVACY_TEST_DBUS_CONFIG") {
                runner.arg(format!("--config-file={config}"));
            }
            let output = runner
                .arg("--")
                .arg(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "tests::private_reader_bus_only_queries_devices",
                    "--nocapture",
                ])
                .env("LUMEN_PRIVACY_BUS_CHILD", "1")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let conn = zbus::Connection::session().await.unwrap();
            // SAFETY: geteuid takes no arguments and returns the effective UID by value.
    let uid = unsafe { libc::geteuid() };
            let inactive = biometric_discover_with(&conn, uid).await.unwrap();
            assert_eq!(inactive["value"], "Provider inactive");
            let present = Arc::new(AtomicBool::new(false));
            let calls = Arc::new(AtomicUsize::new(0));
            let _provider = zbus::connection::Builder::session()
                .unwrap()
                .name("net.reactivated.Fprint")
                .unwrap()
                .serve_at(
                    "/net/reactivated/Fprint/Manager",
                    Reader {
                        present: present.clone(),
                        calls: calls.clone(),
                    },
                )
                .unwrap()
                .build()
                .await
                .unwrap();
            assert_eq!(
                biometric_discover_with(&conn, uid).await.unwrap()["state"],
                "unavailable"
            );
            present.store(true, Ordering::SeqCst);
            assert_eq!(
                biometric_discover_with(&conn, uid).await.unwrap()["state"],
                "reported"
            );
            assert_eq!(calls.load(Ordering::SeqCst), 2);
        });
    }
    #[test]
    fn all_backing_paths_must_be_encrypted() {
        assert!(encrypted(&[
            json!({"type":"lvm","children":[{"type":"crypt"}]})
        ]));
        assert!(!encrypted(&[
            json!({"type":"lvm","children":[{"type":"crypt"},{"type":"part"}]})
        ]));
        assert!(!encrypted(&[]));
    }
    #[test]
    fn strips_btrfs_suffix_and_fails_closed() {
        let mut seen = String::new();
        let status = encryption_status_with(|program, args| {
            if program == "findmnt" {
                Ok(json!({"filesystems":[{"source":"/dev/mapper/main[/persist]"}]}))
            } else {
                seen = args.last().unwrap().to_string();
                Ok(json!({"blockdevices":[{"type":"crypt"}]}))
            }
        });
        assert_eq!(status["state"], "enabled");
        assert_eq!(seen, "/dev/mapper/main");
        assert_eq!(
            encryption_status_with(|_, _| Err("failed".into()))["state"],
            "unknown"
        );
    }
    #[test]
    fn firmware_requires_consistent_flags() {
        let directory = env::temp_dir().join(format!("lumen-privacy-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let write = |name: &str, value: u8| {
            fs::write(
                directory.join(format!("{name}-{EFI_GUID}")),
                [7, 0, 0, 0, value],
            )
            .unwrap()
        };
        assert_eq!(secure_boot_status(&directory)["state"], "unknown");
        write("SecureBoot", 1);
        write("SetupMode", 0);
        assert_eq!(secure_boot_status(&directory)["state"], "enabled");
        write("SetupMode", 1);
        assert_eq!(secure_boot_status(&directory)["state"], "unknown");
        write("SecureBoot", 0);
        assert_eq!(secure_boot_status(&directory)["state"], "disabled");
        write("SecureBoot", 2);
        assert_eq!(secure_boot_status(&directory)["state"], "unknown");
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn reader_reports_are_bounded_and_do_not_claim_authentication() {
        assert_eq!(reported_devices(&[]).unwrap()["state"], "unavailable");
        let one = vec!["/net/reactivated/Fprint/Device/0".to_owned()];
        let reported = reported_devices(&one).unwrap();
        assert_eq!(reported["state"], "reported");
        assert!(
            reported["detail"]
                .as_str()
                .unwrap()
                .contains("does not establish")
        );
        assert!(!reported.to_string().contains("/Device/"));
        assert!(reported_devices(&[one[0].clone(), one[0].clone()]).is_none());
        assert!(reported_devices(&["not-a-reader".to_owned()]).is_none());
        assert!(reported_devices(&vec![one[0].clone(); 65]).is_none());
    }
}
