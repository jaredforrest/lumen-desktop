use super::*;
impl Fixture {
    pub(super) fn tree(&self) -> Result<Vec<Row>> {
        let mut pending = VecDeque::from([Ref(
            "org.a11y.atspi.Registry".into(),
            OwnedObjectPath::try_from("/org/a11y/atspi/accessible/root")?,
        )]);
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        while let Some(r) = pending.pop_front() {
            if rows.len() >= 500 {
                break;
            }
            if r.1.as_str() == "/org/a11y/atspi/null" || !seen.insert(r.clone()) {
                continue;
            }
            let result = self.read_row(&r);
            match result {
                Ok((row, children)) => {
                    rows.push(row);
                    pending.extend(children.into_iter().map(|(n, p)| Ref(n, p)));
                }
                Err(e) => {
                    let mut log = OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(self.output("protocol-errors.log"))?;
                    writeln!(log, "{} {}: {e}", r.0, r.1)?;
                }
            }
        }
        Ok(rows)
    }
    pub(super) fn named(&self, name: &str, showing: bool) -> Result<Option<Row>> {
        let rows = self.tree()?;
        save(
            &self.output("last-tree.json"),
            &json!(rows.iter().map(Row::json).collect::<Vec<_>>()),
        )?;
        Ok(rows
            .into_iter()
            .find(|r| r.name == name && (!showing || r.showing)))
    }
    pub(super) fn must(&self, name: &str, showing: bool) -> Result<Row> {
        wait(name, || self.named(name, showing))
    }
    pub(super) fn proxy<'a>(&'a self, r: &'a Ref, interface: &'a str) -> Result<Proxy<'a>> {
        Ok(Proxy::new(
            self.a11y()?,
            r.0.as_str(),
            r.1.as_str(),
            interface,
        )?)
    }
    fn read_row(&self, r: &Ref) -> Result<(Row, Vec<(String, OwnedObjectPath)>)> {
        let item = Proxy::new(
            self.a11y()?,
            r.0.as_str(),
            r.1.as_str(),
            "org.a11y.atspi.Accessible",
        )?;
        let props = Proxy::new(
            self.a11y()?,
            r.0.as_str(),
            r.1.as_str(),
            "org.freedesktop.DBus.Properties",
        )?;
        let name: OwnedValue = props.call("Get", &("org.a11y.atspi.Accessible", "Name"))?;
        let description: OwnedValue =
            props.call("Get", &("org.a11y.atspi.Accessible", "Description"))?;
        let states: Vec<u32> = item.call("GetState", &())?;
        let has = |i: usize| {
            states
                .get(i / 32)
                .is_some_and(|v| *v & (1 << (i % 32)) != 0)
        };
        let row = Row {
            reference: r.clone(),
            name: String::try_from(name)?,
            description: String::try_from(description)?,
            role: item.call("GetRoleName", &())?,
            focused: has(12),
            checked: has(4),
            focusable: has(11),
            showing: has(25),
            selected: has(23),
            enabled: has(8),
            sensitive: has(24),
        };
        let children = item.call("GetChildren", &())?;
        Ok((row, children))
    }
}
