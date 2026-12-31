use super::*;
pub(super) fn utility_command() -> Result<bool> {
    let mut args = env::args_os().skip(1);
    let Some(action) = args.next() else {
        return Ok(false);
    };
    let Some(action) = action.to_str() else {
        return Err(fail("Invalid speech utility command"));
    };
    if action.starts_with("--") {
        return Ok(false);
    }
    match action {
        "source-proof" => {
            let path = PathBuf::from(args.next().ok_or("Missing source archive")?);
            println!("{}", serde_json::to_string(&source_proof(&path)?)?);
        }
        "configure" => {
            configure_output(&mut args)?;
        }
        "retire" => retire(&PathBuf::from(
            args.next().ok_or("Missing output directory")?,
        ))?,
        "messages" => {
            let path = PathBuf::from(args.next().ok_or("Missing protocol file")?);
            println!(
                "{}",
                serde_json::to_string(&transport_messages(&fs::read_to_string(path)?)?)?
            );
        }
        "utterances" => {
            let path = PathBuf::from(args.next().ok_or("Missing debug file")?);
            println!(
                "{}",
                serde_json::to_string(&utterances(&fs::read_to_string(path)?)?)?
            );
        }
        _ => return Err(fail("Unknown speech utility command")),
    }
    if args.next().is_some() {
        return Err(fail("Unexpected speech utility argument"));
    }
    Ok(true)
}

fn configure_output(args: &mut impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let root = PathBuf::from(args.next().ok_or("Missing output directory")?);
    let dispatcher = PathBuf::from(args.next().ok_or("Missing dispatcher")?);
    let (socket, protocol, command, runtime) = configure(&root, &dispatcher)?;
    println!(
        "{}",
        json!({"address":format!("unix_socket:{}",socket.display()),"socket":socket,"protocol":protocol,
                "emptyBin":root.join("speech-empty-bin"),"command":command})
    );
    runtime.release();
    Ok(())
}
