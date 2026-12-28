use super::*;

struct Module {
    root: PathBuf,
    path: &'static str,
    action: &'static str,
}
#[interface(name = "org.gnome.Orca.Module")]
impl Module {
    async fn list_commands(&self, #[zbus(connection)] conn: &Connection) -> Vec<(String, String)> {
        if self.root.join("lock-on-list").exists() {
            let _ = fs::write(
                self.root.join("lock.json"),
                json!({"available":true,"locked":true,"revision":2}).to_string(),
            );
        }
        if self.root.join("drop-name").exists() {
            let _ = conn.release_name(SERVICE).await;
        }
        if self.root.join("hang-list").exists() {
            std::future::pending::<()>().await;
        }
        vec![(self.action.into(), "Private supported command".into())]
    }
    async fn execute_command(&self, action: &str, repeated: bool) -> bool {
        if let Ok(mut file) = OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.root.join("commands.jsonl"))
        {
            let _ = writeln!(
                file,
                "{}",
                json!({"path":format!("{BASE}{}", self.path),"args":[action,repeated]})
            );
        }
        if self.root.join("hang-execute").exists() {
            std::future::pending::<()>().await;
        }
        true
    }
}
pub(super) async fn serve(root: PathBuf) -> Result<()> {
    let mut builder = zbus::connection::Builder::session()?.name(SERVICE)?;
    for (path, action) in [
        ("WhereAmIPresenter", "WhereAmIBasic"),
        ("SayAllPresenter", "SayAll"),
        ("SpeechManager", "InterruptSpeech"),
    ] {
        builder = builder.serve_at(
            format!("{BASE}{path}"),
            Module {
                root: root.clone(),
                path,
                action,
            },
        )?;
    }
    let _conn = builder.build().await?;
    println!("ready");
    std::future::pending::<()>().await;
    Ok(())
}
