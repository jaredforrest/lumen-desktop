use super::*;
fn sshkey(f: &Harness, name: &str) -> Result<PathBuf> {
    let key = f.private.join(name);
    f.quiet(
        f.o.tool("openssh").join("bin/ssh-keygen"),
        &["-q", "-t", "ed25519", "-N", "", "-f", &s(&key)],
    )?;
    Ok(key)
}
fn descendants(pid: u32) -> Result<Vec<u32>> {
    let mut result = vec![];
    for child in fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))?.split_whitespace()
    {
        let child = child.parse()?;
        result.extend(descendants(child)?);
        result.push(child);
    }
    Ok(result)
}
fn remote_command(f: &mut Harness, name: &str, marker: &str) -> Result<()> {
    let terminal = wait("actual SSH terminal", || {
        Ok(f.semantics()?
            .into_iter()
            .find(|row| row["role"] == "terminal"))
    })?;
    f.focus(&terminal)?;
    let keyboard = f.keyboard.as_mut().ok_or("Keyboard")?;
    keyboard.type_text(&format!("printf {marker} > /home/fixture/private/{name}"))?;
    keyboard.key(&["-k", "Return"])?;
    wait("remote SSH command receipt", || {
        Ok(f.private.join(name).exists().then_some(()))
    })?;
    ensure(
        fs::read_to_string(f.private.join(name))? == marker,
        "Remote command receipt differs",
    )
}
pub(super) fn ssh(f: &mut Harness) -> Result<()> {
    let (server, wrong, known, ssh_home) = setup(f)?;
    if wrong {
        reject_changed_identity(f)?;
    } else if f.o.scenario == "wrong-password" {
        wait("real SSH wrong key rejection", || {
            Ok(f.log("sshd.log").contains("Failed publickey").then_some(()))
        })?;
        ensure(
            !f.log("sshd.log").contains("Accepted publickey"),
            "Wrong SSH identity authenticated",
        )?;
    } else {
        interrupt(f, server)?;
        reconnect(f, server, &ssh_home, &known)?;
    }
    let state = f.semantics()?;
    save(&f.out.join("ssh-semantics.json"), &json!(state))?;
    f.capture("ssh.png")?;
    save(
        &f.out.join("acceptance.json"),
        &json!({"protocol":"SSH","scenario":f.o.scenario,"passed":true,"actualProvider":"Remmina",
                "actualServer":"OpenSSH","authentication":"Ed25519 public key","hostIdentity":"pre-pinned known_hosts",
                "physicalCommandExecuted":f.o.scenario=="authenticated","authenticated":f.o.scenario=="authenticated",
                "transportLossObserved":f.o.scenario=="authenticated","reconnect":if f.o.scenario=="authenticated"{
                    Some("manual same-profile client restart")}else{None}}),
    )
}
fn setup(f: &mut Harness) -> Result<(usize, bool, String, PathBuf)> {
    fs::create_dir("/run/sshd")?;
    fs::create_dir_all("/var/empty")?;
    let host = sshkey(f, "host")?;
    let client = sshkey(f, "client")?;
    let wrong_key = sshkey(f, "wrong")?;
    let authorized = f.private.join("authorized_keys");
    fs::copy(client.with_extension("pub"), &authorized)?;
    fs::set_permissions(&authorized, fs::Permissions::from_mode(0o600))?;
    let (wrong, known, ssh_home) = pin(f, &host)?;
    let server = launch_server(f, &host, &authorized)?;
    let key = if f.o.scenario == "wrong-password" {
        wrong_key
    } else {
        client
    };
    fs::write(
        &f.profile,
        format!(
            "[remmina]\nname=Disposable SSH\nprotocol=SSH\nserver=127.0.0.1:2222\nusername=fixture\nssh_auth=1\nssh_privatekey={}\nviewmode=1\n",
            key.display()
        ),
    )?;
    f.connect()?;
    Ok((server, wrong, known, ssh_home))
}
fn pin(f: &mut Harness, host: &Path) -> Result<(bool, String, PathBuf)> {
    let wrong = f.o.scenario == "wrong-identity";
    let pinned = if wrong {
        sshkey(f, "different-host")?
    } else {
        host.to_owned()
    };
    let public = fs::read_to_string(pinned.with_extension("pub"))?;
    let fields = public.split_whitespace().collect::<Vec<_>>();
    let known = format!("[127.0.0.1]:2222 {} {}\n", fields[0], fields[1]);
    let ssh_home = PathBuf::from("/home/fixture/.ssh");
    fs::create_dir(&ssh_home)?;
    fs::set_permissions(&ssh_home, fs::Permissions::from_mode(0o700))?;
    fs::write(ssh_home.join("known_hosts"), &known)?;
    Ok((wrong, known, ssh_home))
}
fn launch_server(f: &mut Harness, host: &Path, authorized: &Path) -> Result<usize> {
    let config = f.private.join("sshd.conf");
    fs::write(
        &config,
        format!(
            "Port 2222\nListenAddress 127.0.0.1\nHostKey {}\nPidFile {}/sshd.pid\nAuthorizedKeysFile {}\nUsePAM no\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nPubkeyAuthentication yes\nAuthenticationMethods publickey\nStrictModes yes\nAllowUsers fixture\nPermitTTY yes\nLogLevel VERBOSE\n",
            host.display(),
            f.private.display(),
            authorized.display()
        ),
    )?;
    let server = f.launch_s(
        f.o.tool("openssh").join("bin/sshd"),
        &["-D", "-e", "-f", &s(&config)],
        "sshd.log",
    )?;
    wait("actual SSH server", || {
        Ok(f.log("sshd.log")
            .contains("Server listening on 127.0.0.1 port 2222")
            .then_some(()))
    })?;
    Ok(server)
}
fn reject_changed_identity(f: &mut Harness) -> Result<()> {
    wait("changed pre-pinned SSH identity warning", || {
        Ok(f.semantics()?
            .iter()
            .any(|row| {
                row["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains("changed")
                    || row["description"]
                        .as_str()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains("changed")
            })
            .then_some(()))
    })?;
    ensure(
        !f.log("sshd.log").contains("Accepted publickey"),
        "Changed SSH key authenticated",
    )?;
    Ok(())
}
fn interrupt(f: &mut Harness, server: usize) -> Result<()> {
    wait("actual Remmina SSH authentication", || {
        Ok(f.log("sshd.log")
            .contains("Accepted publickey")
            .then_some(()))
    })?;
    remote_command(f, "ssh-command-receipt", "lumen-native-ssh-receipt")?;
    let offset = f.log("remmina.log").len();
    let pid = f.children[server].id();
    let workers = descendants(pid)?;
    ensure(!workers.is_empty(), "No owned SSH connection workers")?;
    for worker in workers {
        unsafe {
            libc::kill(worker as i32, libc::SIGKILL);
        }
    }
    wait("SSH connection worker failure", || {
        let log = f.log("remmina.log");
        Ok(["Remove socket fd from event context", "Close SSH shell"]
            .iter()
            .any(|marker| log.get(offset..).unwrap_or("").contains(marker))
            .then_some(()))
    })?;
    let state = f.semantics()?;
    save(&f.out.join("network-loss-semantics.json"), &json!(state))?;
    f.client_stop()?;
    Ok(())
}
fn reconnect(f: &mut Harness, server: usize, ssh_home: &Path, known: &str) -> Result<()> {
    ensure(
        f.children[server].try_wait()?.is_none(),
        "SSH master stopped unexpectedly",
    )?;
    f.connect()?;
    wait("actual SSH same-profile reconnect", || {
        Ok((f.log("sshd.log").matches("Accepted publickey").count() == 2).then_some(()))
    })?;
    remote_command(f, "ssh-reconnect-receipt", "lumen-native-ssh-reconnected")?;
    ensure(
        fs::read_to_string(ssh_home.join("known_hosts"))? == known,
        "Pinned SSH identity changed",
    )?;
    Ok(())
}
