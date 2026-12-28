use super::*;

impl Opt {
    pub(super) fn parse() -> Result<Self> {
        let mut iter = env::args().skip(1);
        let mode = iter.next().ok_or("mode required")?;
        let mut fields = BTreeMap::new();
        let mut inside = false;
        let mut effects = false;
        while let Some(key) = iter.next() {
            if key == "--inside" {
                inside = true
            } else if key == "--effects" {
                effects = true
            } else {
                fields.insert(key, iter.next().ok_or("missing argument value")?);
            }
        }
        let take = |key: &str| -> Result<PathBuf> {
            Ok(PathBuf::from(
                fields.get(key).ok_or(format!("{key} required"))?,
            ))
        };
        Ok(Self {
            mode,
            atspi: take("--atspi")?,
            launcher: take("--launcher")?,
            sway: take("--sway")?,
            output: take("--output")?,
            inside,
            extras: fields,
            effects,
        })
    }
    pub(super) fn args(&self) -> Vec<String> {
        let mut args = vec![
            self.mode.clone(),
            "--atspi".into(),
            self.atspi.display().to_string(),
            "--launcher".into(),
            self.launcher.display().to_string(),
            "--sway".into(),
            self.sway.display().to_string(),
            "--output".into(),
            self.output.display().to_string(),
            "--inside".into(),
        ];
        for (key, value) in &self.extras {
            args.extend([key.clone(), value.clone()]);
        }
        if self.effects {
            args.push("--effects".into());
        }
        args
    }
    pub(super) fn extra(&self, key: &str) -> Result<PathBuf> {
        Ok(PathBuf::from(
            self.extras.get(key).ok_or(format!("{key} required"))?,
        ))
    }
}
