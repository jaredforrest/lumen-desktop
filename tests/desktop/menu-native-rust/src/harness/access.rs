use super::*;
impl Fixture {
    pub fn named(&self, name: &str) -> Result<Option<Row>> {
        let mut pending = VecDeque::from([Reference(
            "org.a11y.atspi.Registry".into(),
            OwnedObjectPath::try_from("/org/a11y/atspi/accessible/root")?,
        )]);
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        let mut found = None;
        while let Some(reference) = pending.pop_front() {
            if rows.len() >= 1500 {
                break;
            }
            if reference.1.as_str() == "/org/a11y/atspi/null" || !seen.insert(reference.clone()) {
                continue;
            }
            let item = match Proxy::new(
                &self.a11y,
                reference.0.as_str(),
                reference.1.as_str(),
                "org.a11y.atspi.Accessible",
            ) {
                Ok(item) => item,
                Err(_) => continue,
            };
            let result = self.row(&reference, &item);
            if let Ok((row, children)) = result {
                if row.name == name && row.showing {
                    found = Some(row.clone());
                    rows.push(row.json());
                    break;
                }
                rows.push(row.json());
                pending.extend(
                    children
                        .into_iter()
                        .map(|(name, path)| Reference(name, path)),
                );
            }
        }
        save(&self.options.output.join("last-tree.json"), &json!(rows))?;
        Ok(found)
    }
    pub fn action(&self, reference: &Reference) -> Result<bool> {
        let proxy = Proxy::new(
            &self.a11y,
            reference.0.as_str(),
            reference.1.as_str(),
            "org.a11y.atspi.Action",
        )?;
        Ok(proxy.call("DoAction", &(0_i32,))?)
    }
    pub fn focus(&self, reference: &Reference) -> Result<bool> {
        let proxy = Proxy::new(
            &self.a11y,
            reference.0.as_str(),
            reference.1.as_str(),
            "org.a11y.atspi.Component",
        )?;
        Ok(proxy.call("GrabFocus", &())?)
    }
    fn row(
        &self,
        reference: &Reference,
        item: &Proxy<'_>,
    ) -> Result<(Row, Vec<(String, OwnedObjectPath)>)> {
        let properties = Proxy::new(
            &self.a11y,
            reference.0.as_str(),
            reference.1.as_str(),
            "org.freedesktop.DBus.Properties",
        )?;
        let label: OwnedValue = properties.call("Get", &("org.a11y.atspi.Accessible", "Name"))?;
        let label = String::try_from(label)?;
        let role: String = item.call("GetRoleName", &())?;
        let states: Vec<u32> = item.call("GetState", &())?;
        let has = |index: usize| {
            states
                .get(index / 32)
                .is_some_and(|word| *word & (1 << (index % 32)) != 0)
        };
        let row = Row {
            reference: reference.clone(),
            name: label,
            role,
            showing: has(25),
            enabled: has(8),
            focused: has(12),
            checked: has(4),
        };
        let children = item.call("GetChildren", &())?;
        Ok((row, children))
    }
}
