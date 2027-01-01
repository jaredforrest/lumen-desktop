use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let out = PathBuf::from(
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("Missing build output directory"))?,
    );
    println!("cargo:rerun-if-env-changed=LUMEN_INPUT_PROTOCOL");
    let xml = if let Some(path) = env::var_os("LUMEN_INPUT_PROTOCOL") {
        PathBuf::from(path)
    } else {
        let parts = ["protocol", "events", "requests", "interfaces"].map(|name| {
            let file = format!("../protocols/input-method-v2/{name}.xml");
            println!("cargo:rerun-if-changed={file}");
            fs::read_to_string(file)
        });
        let data = parts
            .into_iter()
            .collect::<io::Result<Vec<_>>>()?
            .join("\n");
        let path = out.join("protocol.xml");
        fs::write(&path, data)?;
        path
    };
    for kind in ["interfaces", "client_code"] {
        fs::write(
            out.join(format!("{kind}.rs")),
            format!("wayland_scanner::generate_{kind}!({xml:?});"),
        )?;
    }
    Ok(())
}
