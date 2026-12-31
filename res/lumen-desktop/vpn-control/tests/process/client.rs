use super::{OpenOptions, Read, Write, env, fs, json, process};
pub(super) fn client(name: &str) {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut log = OpenOptions::new()
        .append(true)
        .create(true)
        .open(env::var("VPN_FIXTURE_LOG").unwrap())
        .unwrap();
    let mut recorded = vec![name.to_owned()];
    recorded.extend(args.iter().cloned());
    writeln!(log, "{}", json!(recorded)).unwrap();
    let root = std::path::PathBuf::from(env::var("VPN_FIXTURE_LOG").unwrap())
        .parent()
        .unwrap()
        .to_owned();
    let scenario = fs::read_to_string(root.join("scenario")).unwrap_or_default();
    if name == "tailscale" && args == ["up", "--timeout=2s"] {
        fs::write(root.join("login-started"), "yes").unwrap();
        eprintln!(
            "{}",
            if scenario == "denied" {
                "Access denied"
            } else {
                "context deadline exceeded"
            }
        );
        process::exit(1);
    }
    if name == "tailscale" && args == ["status", "--json"] && !scenario.is_empty() {
        let url = if scenario == "unsafe" {
            "https://evil.example/a/token"
        } else if scenario == "denied" {
            ""
        } else {
            "https://login.tailscale.com/a/fixture_token"
        };
        println!(
            "{}",
            json!({"BackendState":"NeedsLogin","AuthURL":url,"Self":{"Online":false}})
        );
        return;
    }

    reply(name, &args)
}
fn reply(name: &str, args: &[String]) {
    match (name, args) {
        ("mullvad", [status, flag]) if status == "status" && flag == "--json" => println!(
            "{}",
            json!({"state":"connected","details":{"location":{"city":"London","country":"United Kingdom",
                        "ipv4":"private"}}})
        ),
        ("mullvad", [account, get]) if account == "account" && get == "get" => println!(
            "Mullvad account  :    1234567890123456\nExpires at :        2026-11-18 19:35:16 +00:00"
        ),
        ("mullvad", [relay, get]) if relay == "relay" && get == "get" => {
            println!("Location: country gb")
        }
        ("mullvad", [account, login]) if account == "account" && login == "login" => {
            let mut value = String::new();
            std::io::stdin().read_to_string(&mut value).unwrap();
            eprintln!("Failed for {}", value.trim());
            process::exit(1);
        }
        ("mullvad", [connect]) if connect == "connect" => println!("connected"),
        ("tailscale", [status, flag]) if status == "status" && flag == "--json" => println!(
            "{}",
            json!({"BackendState":"Running","Self":{"Online":true},"CurrentTailnet":{"Name":"private.test"},
                    "Peer":{"one":{"Online":true,"ExitNodeOption":true,"ID":"node-1","DNSName":"london.private.test."},
                        "two":{"Online":false}},"ExitNodeStatus":{"ID":"node-1"},"Health":[]})
        ),
        ("tailscale", [set, node]) if set == "set" && node == "--exit-node=node-1" => {
            println!("set")
        }
        _ => panic!("unexpected {name} argv: {args:?}"),
    }
}
