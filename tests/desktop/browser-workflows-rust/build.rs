use std::{env, io, process::Command};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=page.ts");
    let output = env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("missing OUT_DIR"))?;
    let status = Command::new("tsc")
        .args(["--strict", "--target", "ES2022", "--module", "preserve"])
        .args(["--noEmitOnError", "page.ts", "--outDir"])
        .arg(output)
        .status()?;
    if !status.success() {
        return Err(io::Error::other("fixture page compilation failed"));
    }
    Ok(())
}
