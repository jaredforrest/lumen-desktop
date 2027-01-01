#[path = "aliases.rs"]
mod aliases;
use super::*;
use aliases::{create_alias, verify_alias};
struct Case<'a> {
    app: &'a str,
    tool: &'a Path,
    out: &'a Path,
    original: &'a Path,
    extension: &'a str,
    before: &'a str,
    main: &'a str,
    suffix: &'a str,
    edit: (String, Value),
    flag: &'a str,
    source_flag: &'a str,
}
pub(super) struct Format<'a> {
    pub(super) app: &'a str,
    pub(super) extension: &'a str,
    pub(super) suffix: &'a str,
    pub(super) main: &'a str,
    pub(super) edit: (&'a str, Value),
}

pub(super) fn provider(
    o: &Options,
    tool: &Path,
    items: &[(String, Value)],
    Format {
        app,
        extension,
        suffix,
        main,
        edit,
    }: Format<'_>,
    records: &mut Vec<Value>,
) -> Result<()> {
    let out = &o.output;
    let original = out.join(format!("{app}-original.{extension}"));
    let flag = if app == "gridcraft" {
        "--out"
    } else {
        "--save"
    };
    let source_flag = if app == "wordcraft" { "--file" } else { "--in" };
    let created = invoke(
        tool,
        &run_args(items, &original, flag, None, source_flag),
        out,
        &format!("{app}-create"),
    )?;
    ensure(
        created.status.success(),
        format!(
            "{app} creation failed: {}",
            String::from_utf8_lossy(&created.stderr)
        ),
    )?;
    let before = formats::digest(&original)?;
    let case = Case {
        app,
        out,
        tool,
        original: &original,
        extension,
        before: &before,
        main,
        suffix,
        edit: (edit.0.to_owned(), edit.1),
        flag,
        source_flag,
    };
    case.aliases(records)?;
    case.invalid_parent(records)?;
    case.failed_publication(records)?;
    case.ordinary(records)
}
impl Case<'_> {
    fn publish(&self, target: &Path, label: &str) -> Result<std::process::Output> {
        invoke(
            self.tool,
            &run_args(
                std::slice::from_ref(&self.edit),
                target,
                self.flag,
                Some(self.original),
                self.source_flag,
            ),
            self.out,
            label,
        )
    }
    fn aliases(&self, records: &mut Vec<Value>) -> Result<()> {
        let Self {
            app,
            out,
            extension,
            original,
            before,
            main,
            suffix,
            ..
        } = *self;
        for kind in [
            "legacy-hardlink",
            "legacy-symlink",
            "destination-hardlink",
            "destination-symlink",
        ] {
            let target = out.join(format!("{app}-{kind}.{extension}"));
            let alias = PathBuf::from(format!("{}{suffix}", target.display()));
            create_alias(kind, original, &alias, &target)?;
            let result = self.publish(&target, &format!("{app}-{kind}"))?;
            ensure(
                result.status.success(),
                format!(
                    "{app} {kind} failed: {}",
                    String::from_utf8_lossy(&result.stderr)
                ),
            )?;
            ensure(
                formats::digest(&original)? == before,
                "Original changed during save copy",
            )?;
            package_contains(&target, main, "Edited copy marker")?;
            verify_alias(kind, original, &alias, &target, before)?;
            records.push(json!({"app":app,"case":kind,"passed":true}));
        }
        Ok(())
    }
    fn invalid_parent(&self, records: &mut Vec<Value>) -> Result<()> {
        let Self {
            app,
            out,
            extension,
            original,
            before,
            ..
        } = *self;
        let fifo = out.join(format!("{app}-fifo"));
        let path = std::ffi::CString::new(fifo.as_os_str().as_encoded_bytes())?;
        ensure(
            // SAFETY: The local CString owns the terminated FIFO path through mkfifo.
            unsafe { libc::mkfifo(path.as_ptr(), 0o600) } == 0,
            "FIFO creation failed",
        )?;
        let invalid = fifo.join(format!("copy.{extension}"));
        let result = self.publish(&invalid, &format!("{app}-fifo"))?;
        ensure(
            !result.status.success() && formats::digest(&original)? == before,
            "Non-directory parent accepted",
        )?;
        records.push(json!({"app":app,"case":"non-directory-parent-refused","passed":true}));
        Ok(())
    }
    fn failed_publication(&self, records: &mut Vec<Value>) -> Result<()> {
        let Self {
            app,
            out,
            extension,
            original,
            before,
            ..
        } = *self;
        let directory = out.join(format!("{app}-directory.{extension}"));
        fs::create_dir(&directory)?;
        let result = self.publish(&directory, &format!("{app}-directory"))?;
        ensure(
            !result.status.success() && directory.is_dir() && formats::digest(&original)? == before,
            "Directory publication not refused",
        )?;
        ensure(
            !fs::read_dir(out)?.any(|entry| {
                entry.is_ok_and(|e| e.file_name().to_string_lossy().starts_with(".lumen-save-"))
            }),
            "Temporary save file leaked",
        )?;
        records.push(json!({"app":app,"case":"failed-publication-cleaned","passed":true}));
        Ok(())
    }
    fn ordinary(&self, records: &mut Vec<Value>) -> Result<()> {
        let Self {
            app,
            original,
            main,
            ..
        } = *self;
        fs::set_permissions(&original, fs::Permissions::from_mode(0o640))?;
        let result = self.publish(&original, &format!("{app}-ordinary-save"))?;
        ensure(result.status.success(), "Ordinary save failed")?;
        package_contains(&original, main, "Edited copy marker")?;
        ensure(
            original.metadata()?.permissions().mode() & 0o777 == 0o640,
            "Existing permissions changed",
        )?;
        records.push(json!({"app":app,"case":"ordinary-save","passed":true}));
        Ok(())
    }
}
