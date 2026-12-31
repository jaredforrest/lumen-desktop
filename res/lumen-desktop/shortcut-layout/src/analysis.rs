use super::{
    Activation, BTreeMap, BTreeSet, Binding, Model, Value, charge, json, modifiers, text, xkb,
};

type Conflicts = BTreeSet<(usize, usize)>;
pub(super) struct Analysis<'a> {
    records: &'a [Binding],
    model: &'a Model,
    mode: &'a str,
    seat_name: &'a str,
    activations: Vec<BTreeSet<Activation>>,
    conflicts: Conflicts,
}
fn collisions(
    records: &[Binding],
    activations: &[BTreeSet<Activation>],
) -> Result<Conflicts, String> {
    let mut by_activation: BTreeMap<Activation, Vec<usize>> = BTreeMap::new();
    let mut memberships = 0;
    for (index, values) in activations.iter().enumerate() {
        for value in values {
            memberships += 1;
            if memberships > 524288 {
                return Err("Keyboard activation limit exceeded".into());
            }
            by_activation.entry(*value).or_default().push(index);
        }
    }
    let mut conflicts: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut comparisons = 0;
    for group in by_activation.values() {
        for (at, left) in group.iter().enumerate() {
            for right in &group[at + 1..] {
                comparisons += 1;
                if comparisons > 1_048_576 {
                    return Err("Keyboard collision analysis limit exceeded".into());
                }
                if records[*left].overlaps(&records[*right]) {
                    conflicts.insert((*left, *right));
                }
            }
        }
    }
    Ok(conflicts)
}
impl<'a> Analysis<'a> {
    pub(super) fn new(
        records: &'a [Binding],
        model: &'a Model,
        layout: u32,
        mode: &'a str,
        seat_name: &'a str,
    ) -> Result<Self, String> {
        let activations = records
            .iter()
            .map(|r| r.activation(model, layout))
            .collect::<Vec<_>>();
        let conflicts = collisions(records, &activations)?;
        Ok(Self {
            records,
            model,
            mode,
            seat_name,
            activations,
            conflicts,
        })
    }
    pub(super) fn diagnose(&self, diagnostics: &mut BTreeSet<String>) {
        let records = self.records;
        let conflicts = &self.conflicts;
        let seat_name = self.seat_name;
        if !conflicts.is_empty() {
            diagnostics.insert(format!(
                "Physical shortcut collision detected on {seat_name}: {} native binding pairs",
                conflicts.len()
            ));
        }
        if records.iter().any(|r| r.keys.len() != 1) {
            diagnostics
                .insert("Multi-key native bindings require separate sequence analysis".into());
        }
        if records.iter().any(|r| r.device != "*") {
            diagnostics.insert(
                "Device-specific bindings are observed; current seat keymap cannot certify every device keymap".into());
        }
    }
    pub(super) fn native_rows(&self, remaining_output: &mut usize) -> Result<Vec<Value>, String> {
        let conflicts = &self.conflicts;
        let activations = &self.activations;
        let mut native_rows = Vec::new();
        for (index, r) in self.records.iter().enumerate() {
            let others = conflicts
                .iter()
                .filter_map(|(a, b)| {
                    if *a == index {
                        Some(*b)
                    } else if *b == index {
                        Some(*a)
                    } else {
                        None
                    }
                })
                .take(16)
                .collect::<Vec<_>>();
            let row = json!({"index":index,"activeMode":r.mode==self.mode,"identity":r.identity(),
                    "label":"Custom shortcut / command identity unverified",
                    "keycaps":self.model.labels(&activations[index]),"conflicts":others,
                    "reachable":!activations[index].is_empty()});
            charge(&row, remaining_output)?;
            native_rows.push(row);
        }

        Ok(native_rows)
    }
    pub(super) fn declared(
        &self,
        rows: &[Value],
        remaining_output: &mut usize,
    ) -> Result<Vec<Value>, String> {
        let mut declared = Vec::new();
        for row in rows.iter().filter(|r| r["enabled"] == true) {
            let row = self.declaration(row)?;
            charge(&row, remaining_output)?;
            declared.push(row);
        }
        Ok(declared)
    }
    fn declaration(&self, row: &Value) -> Result<Value, String> {
        let mode = self.mode;
        let seat_name = self.seat_name;
        let model = self.model;
        let conflicts = &self.conflicts;
        let id = text(row, "id", 512)?;
        let action = text(row, "action", 512)?;
        let physical = &row["physical"];
        let symbol = xkb::symbol(text(physical, "key", 512)?);
        let mods = modifiers(
            physical,
            "Invalid declared modifiers",
            "Unknown declared modifier",
        )?;
        let row_mode = text(row, "mode", 128)?;
        let device = text(physical, "device", 256)?;
        let release = text(physical, "trigger", 16)? == "release";
        let matching = self.matching(symbol, mods, row_mode, device, release);
        let values = model.activations("symbol", symbol, mods);
        let collision = matching
            .iter()
            .any(|i| conflicts.iter().any(|(a, b)| a == i || b == i));

        let hint_available = mode == "default"
            && row_mode == mode
            && device == "*"
            && matching.len() == 1
            && !collision
            && !values.is_empty();
        Ok(json!({
                    "id": id,
                    "action": action,
                    "seat": seat_name,
                    "keycaps": model.labels(&values),
                    "present": !matching.is_empty(),
                    "collision": collision,
                    "hintAvailable": hint_available
        }))
    }
    fn matching(
        &self,
        symbol: u32,
        mods: u8,
        row_mode: &str,
        device: &str,
        release: bool,
    ) -> Vec<usize> {
        self.records
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.kind == "symbol"
                    && r.keys == [symbol]
                    && r.mods == mods
                    && r.mode == row_mode
                    && r.device == device
                    && r.release == release
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    }
}
