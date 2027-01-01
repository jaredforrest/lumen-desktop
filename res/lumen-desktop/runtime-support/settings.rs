//! One request per process, or a long-lived watch stream.
use serde_json::Value;
use std::io::BufRead;

pub fn run(
    watch: fn() -> Result<(), String>,
    handle: fn(&Value) -> Result<Value, String>,
    failure: fn(String) -> Value,
) {
    if std::env::args().nth(1).as_deref() == Some("watch") {
        if let Err(error) = watch() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let mut line = String::new();
    let result = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| e.to_string())
        .and_then(|_| {
            serde_json::from_str::<Value>(line.lines().next().unwrap_or(""))
                .map_err(|e| e.to_string())
        })
        .and_then(|request| handle(&request));
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => println!("{}", failure(error)),
    }
}
