//! Focus and hide native containers using the shared activation policy.
use lumen_window_policy::{app_focus_command, focus_command, titles, visibility_command};
use serde_json::Value;
use std::{
    env,
    io::Read,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
mod activation;
mod capture;
mod fullscreen;
mod ipc;
mod requests;
#[cfg(test)]
mod tests;
use ipc::swaymsg;
fn option_value<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>> {
    let positions = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| *arg == name)
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    if positions.len() > 1 {
        return Err(format!("Duplicate option {name}"));
    }
    positions
        .first()
        .map(|index| {
            args.get(index + 1)
                .map(String::as_str)
                .ok_or(format!("Missing value for {name}"))
        })
        .transpose()
}
fn validate_options(args: &[String]) -> Result<()> {
    let mut index = 2;
    let mut seen = std::collections::HashSet::new();
    while index < args.len() {
        let name = args[index].as_str();
        if !seen.insert(name.to_string()) {
            return Err(format!("Duplicate option {name}"));
        }
        if name == "--no-switch-space" {
            index += 1;
            continue;
        }
        if ![
            "--action",
            "--activate-titles",
            "--app-action",
            "--previous-app",
            "--previous-title",
        ]
        .contains(&name)
        {
            return Err(format!("Unknown option: {name}"));
        }
        let value = args
            .get(index + 1)
            .filter(|value| !value.starts_with("--"))
            .ok_or(format!("Missing value for {name}"))?;
        if name == "--action"
            && !["close", "minimize", "fill", "fullscreen"].contains(&value.as_str())
        {
            return Err("Unsupported window action".into());
        }
        if name == "--app-action" && !["hide", "hide-others"].contains(&value.as_str()) {
            return Err("Unsupported application visibility action".into());
        }
        index += 2;
    }
    Ok(())
}
fn run(args: &[String]) -> Result<()> {
    if args.first().is_some_and(|arg| arg == "--exit-fullscreen") {
        return fullscreen::exit(args);
    }
    if args
        .first()
        .is_some_and(|arg| arg == "--capture" || arg == "--captured")
    {
        return requests::captured_request(args);
    }
    activation::activate(args)
}
fn native_nodes<'a>(node: &'a Value, out: &mut Vec<&'a Value>, depth: usize) -> Result<()> {
    if depth > 64 || out.len() > 8192 {
        return Err("Window inventory exceeds its bound".into());
    }
    out.push(node);
    for key in ["nodes", "floating_nodes"] {
        for child in node[key].as_array().into_iter().flatten() {
            native_nodes(child, out, depth + 1)?;
        }
    }
    Ok(())
}
fn main() {
    if let Err(error) = run(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("Unable to focus window: {error}");
        std::process::exit(1);
    }
}
