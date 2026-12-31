use super::{Path, Result, Value, env, fs, json, output, runtime, stop};
pub(super) fn dictation(action: &str) -> Result<Value> {
    let recording = runtime()?.join("lumen-dictation.wav");
    let path = recording.to_str().ok_or("Invalid recording path")?;
    match action {
        "dictation-start" => start(&recording, path),
        "dictation-cancel" | "dictation-finish" => {
            stop("lumen-dictation.service");
            let result = (|| -> Result<Value> {
                if action == "dictation-cancel" {
                    return Ok(json!({"recording":false,"message":"Recording discarded"}));
                }
                if fs::metadata(&recording).map(|m| m.len()).unwrap_or(0) < 1000 {
                    return Err("No microphone audio was captured".into());
                }
                let model = env::var("LUMEN_DICTATION_MODEL").unwrap_or_default();
                if !Path::new(&model).is_file() {
                    return Err("The local speech model is unavailable".into());
                }
                let base = runtime()?.join(format!("lumen-transcript-{}", std::process::id()));
                fs::create_dir(&base).map_err(|e| e.to_string())?;
                let transcript = base.join("transcript");
                let result = output(
                    "whisper-cli",
                    &[
                        "-m",
                        &model,
                        "-f",
                        path,
                        "-l",
                        "en",
                        "-t",
                        "4",
                        "-otxt",
                        "-of",
                        transcript.to_str().ok_or("Invalid transcript path")?,
                        "-nt",
                        "-np",
                    ],
                    90,
                )
                .and_then(|_| {
                    fs::read_to_string(transcript.with_extension("txt")).map_err(|e| e.to_string())
                });
                let _ = fs::remove_dir_all(base);
                Ok(
                    json!({"text":result?.trim(),"message":"Transcribed locally · review before inserting",
                            "recording":false}),
                )
            })();
            let _ = fs::remove_file(recording);
            result
        }
        _ => Err("Unknown dictation action".into()),
    }
}
fn start(recording: &Path, path: &str) -> Result<Value> {
    stop("lumen-dictation.service");
    let _ = fs::remove_file(recording);
    output(
        "systemd-run",
        &[
            "--user",
            "--collect",
            "--quiet",
            "--unit=lumen-dictation",
            "--property=KillSignal=SIGINT",
            "--property=RuntimeMaxSec=120",
            "--property=UMask=0077",
            &format!("--setenv=PATH={}", env::var("PATH").unwrap_or_default()),
            &format!("--setenv=XDG_RUNTIME_DIR={}", runtime()?.display()),
            "pw-record",
            "--rate=16000",
            "--channels=1",
            "--format=s16",
            path,
        ],
        8,
    )?;
    Ok(json!({"recording":true,"message":"Recording · microphone active · maximum 2 minutes"}))
}
