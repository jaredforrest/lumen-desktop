use super::{Args, Observer, Path, Result, checked, owned_current, owned_geometry, run};
fn owned_dispatch(
    args: &Args,
    owner: u32,
    start: u64,
    path: &Path,
    session: (u64, u64, i128),
    captured: u64,
    operation: &str,
) -> Result<()> {
    let (_, row) = owned_current(args, owner, start, path, session, captured)?;
    if !owned_geometry::enabled() || !owned_geometry::eligible(&row) {
        return Err("Owned restoration is no longer permitted".into());
    }
    checked(operation).map_err(|_| "Owned geometry request rejected".into())
}

fn available(target: &str) -> Result<bool> {
    let valid = target.len() <= 128
        && !target.is_empty()
        && target
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte));
    Ok(valid
        && run(&["-t", "get_outputs"])?
            .as_array()
            .is_some_and(|outputs| {
                outputs
                    .iter()
                    .any(|output| output["name"] == target && output["active"] == true)
            }))
}
impl Observer<'_> {
    pub(super) fn restore(&self) -> (bool, String) {
        let Self {
            args, supported, ..
        } = *self;
        let mut restored = false;
        let mut restore_error = String::new();
        if owned_geometry::enabled() && !supported {
            restore_error =
                "Remembered placement requires the updated compositor at next login".into();
        }
        if args.restore_owned && supported && owned_geometry::enabled() {
            let attempt = self.attempt_restore();
            match attempt {
                Ok(value) => restored = value,
                Err(error) => restore_error = error,
            }
        }
        (restored, restore_error)
    }
    fn attempt_restore(&self) -> Result<bool> {
        let Self {
            args,
            owner,
            start,
            path,
            session,
            captured,
            key,
            ref store,
            ..
        } = *self;
        let Some(saved) = store.get(key)? else {
            return Ok(false);
        };
        let (mut current_tree, mut row) =
            owned_current(args, owner, start, &path, session, captured)?;
        if !owned_geometry::eligible(&row) {
            return Ok(false);
        }
        let target = saved["output"].as_str().ok_or("Invalid saved output")?;
        if available(target)? {
            owned_dispatch(
                args,
                owner,
                start,
                &path,
                session,
                captured,
                &format!("[con_id={captured}] move container to output \"{target}\""),
            )?;
            (current_tree, row) = owned_current(args, owner, start, &path, session, captured)?;
        }
        let _ = current_tree;
        let (margin_width, margin_height) = args.margins.unwrap_or((0, 0));
        let Some(plan) = owned_geometry::restore_plan(
            &row,
            &saved,
            args.min_width,
            args.min_height,
            margin_width,
            margin_height,
        )?
        else {
            return Ok(false);
        };
        owned_dispatch(
            args,
            owner,
            start,
            &path,
            session,
            captured,
            &format!(
                "[con_id={captured}] resize set width {} px height {} px, move absolute position {} px {} px",
                plan["outerWidth"], plan["outerHeight"], plan["x"], plan["y"]
            ),
        )?;
        Ok(true)
    }
}
