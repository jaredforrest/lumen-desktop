// Build the same nonce-bound review document for Cargo and offline verification.
use std::{env, fs, io, path::PathBuf, process::Command};

const SCRIPTS: [&str; 3] = ["review", "credentials", "ui"];

fn main() -> io::Result<()> {
    let out =
        PathBuf::from(env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("missing OUT_DIR"))?);
    let mut compiler = Command::new("tsc");
    println!("cargo:rerun-if-changed=web");
    compiler.args(["-p", "web", "--outDir"]).arg(&out);
    if !compiler.status()?.success() {
        return Err(io::Error::other(
            "phone review TypeScript compilation failed",
        ));
    }
    let mut script = String::new();
    for name in SCRIPTS {
        script.push_str(&fs::read_to_string(out.join(format!("{name}.js")))?);
        script.push('\n');
    }
    println!("cargo:rerun-if-changed=src/index.html");
    let page = fs::read_to_string("src/index.html")?;
    if page.matches("/*__REVIEW_SCRIPT__*/").count() != 1
        || page.matches("__NONCE__").count() != 1
        || script.to_ascii_lowercase().contains("</script")
        || script.contains("__NONCE__")
    {
        return Err(io::Error::other("invalid phone review script boundary"));
    }
    fs::write(
        out.join("index.html"),
        page.replace("/*__REVIEW_SCRIPT__*/", &script),
    )
}
