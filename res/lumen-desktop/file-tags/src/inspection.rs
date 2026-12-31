use super::{Result, Value, cpath, expected_identity, json, path, projection, read_raw_path};
pub(super) fn link_error(code: i32) -> (&'static str, &'static str) {
    match code {
        libc::ENOENT | libc::ENOTDIR => ("broken", "The symbolic-link target is missing."),
        libc::ELOOP => (
            "chain-limit",
            "The symbolic-link chain is cyclic or exceeds the operating-system limit.",
        ),
        libc::EACCES | libc::EPERM => (
            "permission-denied",
            "Permission to inspect the symbolic-link target was denied.",
        ),
        _ => ("unavailable", "The symbolic-link target is unavailable."),
    }
}

pub(super) fn describe_link(request: &Value) -> Result<Value> {
    let mode = request["mode"]
        .as_u64()
        .filter(|value| *value <= u32::MAX as u64)
        .ok_or("Invalid file mode")? as libc::mode_t;
    if mode & libc::S_IFMT != libc::S_IFLNK {
        return Ok(
            json!({"link":false,"directory":mode & libc::S_IFMT == libc::S_IFDIR,
            "linkStatus":"","linkError":"","linkDetail":""}),
        );
    }
    let path = cpath(path(request, "path")?)?;
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::stat(path.as_ptr(), &mut info) } == 0 {
        return Ok(
            json!({"link":true,"directory":info.st_mode & libc::S_IFMT == libc::S_IFDIR,
            "linkStatus":"resolved","linkError":"",
            "linkDetail":"Resolved symbolic link; opening follows its target."}),
        );
    }
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    let (state, message) = link_error(code);
    let message = format!(
        "{message} Use File Info to inspect the target or remove the link; this does not remove the target."
    );
    Ok(
        json!({"link":true,"directory":false,"linkStatus":state,"linkError":message,"linkDetail":message}),
    )
}

pub(super) fn identity_details(request: &Value) -> Result<Value> {
    let device = request["device"]
        .as_u64()
        .ok_or("Unsupported native file identity")?;
    let inode = request["inode"]
        .as_u64()
        .ok_or("Unsupported native file identity")?;
    let expected = expected_identity(&request["expected"])?;
    let mode = request["mode"].as_u64().unwrap_or(0);
    let links = request["nlink"].as_u64();
    Ok(
        json!({"wire":{"device":device.to_string(),"inode":inode.to_string()},
        "renameFollow":mode & libc::S_IFMT as u64 != libc::S_IFDIR as u64 && links==Some(1),
        "matches":expected.is_none_or(|value| value==(device,inode))}),
    )
}

pub(super) fn inspect(request: &Value) -> Result<Value> {
    let mut result = projection(read_raw_path(path(request, "path")?));
    let link = describe_link(request)?;
    let identity = identity_details(request)?;
    result["linkState"] = link;
    result["identity"] = identity["wire"].clone();
    result["renameFollow"] = identity["renameFollow"].clone();
    Ok(result)
}
