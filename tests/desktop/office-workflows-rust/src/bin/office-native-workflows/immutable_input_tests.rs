use super::*;
use std::os::unix::fs::symlink;

#[test]
fn caller_aliases_resolve_to_store_files_and_directories() -> Result<()> {
    let shell = env::split_paths(&env::var_os("PATH").ok_or("PATH required")?)
        .map(|directory| directory.join("sh"))
        .find(|path| path.is_file())
        .ok_or("Pinned shell required")?
        .canonicalize()?;
    let parent = shell.parent().ok_or("Pinned directory required")?;
    let folder = env::temp_dir().join(format!("office-input-alias-{}", std::process::id()));
    fs::create_dir(&folder)?;
    let result = check_aliases(&folder, &shell, parent);
    fs::remove_dir_all(folder)?;
    result
}
fn check_aliases(folder: &Path, shell: &Path, parent: &Path) -> Result<()> {
    let binary = folder.join("binary");
    let chain = folder.join("chained-binary");
    let directory = folder.join("directory");
    symlink(&shell, &binary)?;
    symlink(&binary, &chain)?;
    symlink(parent, &directory)?;
    ensure(
        executable(&chain)? == shell,
        "Executable alias escaped unresolved",
    )?;
    ensure(
        immutable_input(&directory, true)? == parent,
        "Directory alias escaped unresolved",
    )?;
    ensure(
        immutable_input(&directory, false).is_err(),
        "Directory accepted as manifest",
    )?;
    ensure(
        immutable_input(&binary, true).is_err(),
        "File accepted as runtime directory",
    )?;
    check_mutable_paths(folder)
}
fn check_mutable_paths(folder: &Path) -> Result<()> {
    let outside = folder.join("mutable-file");
    fs::write(&outside, "mutable")?;
    ensure(
        immutable_input(&outside, false).is_err(),
        "Mutable host input accepted",
    )?;
    ensure(
        immutable_input(&folder, true).is_err(),
        "Mutable host directory accepted",
    )?;
    symlink(folder.join("missing"), folder.join("dangling"))?;
    ensure(
        immutable_input(&folder.join("dangling"), false).is_err(),
        "Dangling alias accepted",
    )?;
    Ok(())
}
