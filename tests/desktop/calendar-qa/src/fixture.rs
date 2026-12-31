use super::*;
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir(to)?;
    for item in fs::read_dir(from)? {
        let item = item?;
        let kind = item.file_type()?;
        let dest = to.join(item.file_name());
        if kind.is_dir() {
            copy_tree(&item.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(item.path(), dest)?;
        } else {
            return Err(format!("unsupported asset: {}", item.path().display()).into());
        }
    }
    Ok(())
}

pub(super) fn backend() -> Result<()> {
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
    if env::var("CALENDAR_FIXTURE_MODE").ok().as_deref() == Some("popover") {
        if !matches!(request["action"].as_str(), Some("list" | "load" | "sync")) {
            return Err("Calendar UI regression attempted a mutation".into());
        }
        let month = request["month"].as_str().unwrap_or("2026-10-01");
        let day = request["selectedDate"].as_str().unwrap_or("2026-10-14");
        let events=(0..8).map(|index| json!({
            "id":index.to_string(),
            "title":if index==0 {String::from("A long project review title that must remain readable")}
            else {format!("Example appointment {index}")},
            "startTime":"09:00","endTime":"10:00","allDay":false,"provider":"Google",
            "calendar":if index%2==1 {"Work"} else {"Personal"},
            "color":if index%2==1 {"#aa44cc"} else {"#008855"},
            "date":day,"endDate":day,"notes":"Synthetic fixture","location":"Test room",
            "editable":true,"editStart":format!("{day}T09:00"),"editEnd":format!("{day}T10:00"),
            "accountGeneration":"fixture","calendarId":"work","eventId":index.to_string()
        })).collect::<Vec<_>>();
        println!(
            "{}",
            json!({
                "configured":true,"timezone":"Europe/London","lastSuccess":"2026-10-14T09:00:00Z",
                "month":month,"date":day,"events":events,"monthEvents":events,"days":[day],"total":8,
                "providers":[{"id":"google","name":"Google","configured":true,"generation":"fixture",
                    "calendars":[{"id":"work","name":"Work","accessRole":"writer"}]}]
            })
        );
        return Ok(());
    }
    if matches!(request["action"].as_str(), Some("create" | "update")) {
        println!(
            "{}",
            json!({"error":"Fixture save failed: reconnect and try again."})
        );
    } else {
        println!(
            "{}",
            fs::read_to_string(env::var("CALENDAR_FIXTURE_JSON")?)?
        );
    }
    Ok(())
}

fn fixture_data() -> Value {
    json!({
        "events":[{"accountGeneration":"fixture-generation","id":"fixture-event","title":"Planning lunch",
            "location":"Local fixture","notes":"First line\nSecond line","allDay":false,
            "editStart":"2026-10-08T12:00","editEnd":"2026-10-08T13:00","calendarId":"fixture",
            "eventId":"fixture-event","etag":"etag","provider":"Google","calendar":"Personal",
            "editable":true,"recurring":false,"date":"2026-10-08","endDate":"2026-10-08",
            "startTime":"12:00","endTime":"13:00"}],
        "days":["2026-10-08"],"total":1,"configured":true,
        "providers":[{"id":"google","name":"Google","generation":"fixture-generation","configured":true,
            "lastSuccess":"2026-10-08T12:00:00Z","calendars":[{"id":"fixture","name":"Personal",
                    "accessRole":"owner"}]}],
        "lastSuccess":"2026-10-08T12:00:00Z","syncError":"","warning":""
    })
}

fn write_ui(args: &Args, output: &Path) -> Result<PathBuf> {
    let ui = output.join("fixture.qml");
    let qml = match args.mode {
        Mode::Card => include_str!("../calendar-card.qml").to_owned(),
        Mode::Window => include_str!("../calendar-window.qml").to_owned(),
        Mode::Popover => include_str!("../calendar-popover.qml").to_owned(),
        Mode::Toggle => {
            let palettes = fs::read_to_string(
                args.assets
                    .parent()
                    .ok_or("Missing appearance asset parent")?
                    .join("appearance/palette.json"),
            )?;
            include_str!("../calendar-toggle.qml")
                .replace("PALETTES_JSON", &palettes)
                .replace(
                    "OUTPUT_DIRECTORY_JSON",
                    &serde_json::to_string(&output.to_string_lossy())?,
                )
        }
    };
    fs::write(&ui, qml)?;
    Ok(ui)
}

impl Session {
    pub(super) fn new(args: &Args) -> Result<Self> {
        let output = fs::canonicalize(&args.output)?;
        copy_tree(&args.assets, &output.join("source"))?;
        let ui = write_ui(args, &output)?;
        let bin = output.join("bin");
        fs::create_dir(&bin)?;
        if matches!(args.mode, Mode::Popover) {
            fs::create_dir_all(output.join("home"))?;
            fs::create_dir_all(output.join("state/lumen-desktop/session"))?;
        }
        symlink(env::current_exe()?, bin.join("lumen-calendar"))?;
        fs::write(
            output.join("fixture.json"),
            serde_json::to_vec(&fixture_data())?,
        )?;
        let runtime =
            PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR missing")?);
        let env = environment::build(args, &bin, &output)?;
        Ok(Self {
            mode: args.mode,
            output,
            runtime,
            ui,
            env,
            children: Vec::new(),
        })
    }
}
