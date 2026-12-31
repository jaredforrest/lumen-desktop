use super::{BTreeSet, Binding, Digest, Model, Observer, Sha256, Value, json, number, text};

use super::analysis::Analysis;

fn native_bindings(scope: &Value) -> Result<(&str, Vec<Binding>), String> {
    if scope["version"] != 1 || scope["bounded"] != true {
        return Err("Native binding metadata unavailable or exceeds limits".into());
    }
    let mode = text(scope, "activeMode", 128)?;
    let records = scope["records"]
        .as_array()
        .filter(|a| a.len() <= 2048)
        .ok_or("Native binding limit exceeded")?
        .iter()
        .map(Binding::read)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((mode, records))
}
fn configured(registry: &Value) -> Result<&[Value], String> {
    if registry["version"] != 1 || registry["valid"] != true {
        return Err("Configured shortcut registry unavailable".into());
    }
    let rows = registry["bindings"]
        .as_array()
        .filter(|a| a.len() <= 4096)
        .ok_or("Configured shortcut limit exceeded")?;
    Ok(rows)
}
impl Observer {
    pub fn observe(
        &mut self,
        seats: &Value,
        registry: &Value,
        session: &str,
    ) -> Result<Value, String> {
        let seats = seats
            .as_array()
            .filter(|s| !s.is_empty() && s.len() <= 16)
            .ok_or("Keyboard seat count exceeds limits")?;
        let scope = &seats[0]["lumen_shortcut_layout"]["bindings"];
        let (mode, records) = native_bindings(scope)?;
        let rows = configured(registry)?;
        let mut output = Vec::new();
        let mut remaining_output = 1_500_000usize;
        let mut fingerprints = Vec::new();
        let mut diagnostics = BTreeSet::new();
        diagnostics
            .insert("Native chord metadata does not verify opaque command identity".to_string());
        if mode != "default" {
            diagnostics.insert(format!(
                "Mode {mode}: default-mode menu hints are suspended"
            ));
        }
        for seat in seats {
            let (seat_name, name, layout, cache_key) = self.prepare(seat)?;
            let model = &self.cache[&cache_key];
            fingerprints.push(json!([seat_name, name, layout, cache_key]));

            let analysis = Analysis::new(&records, model, layout, mode, seat_name)?;
            analysis.diagnose(&mut diagnostics);
            let native_rows = analysis.native_rows(&mut remaining_output)?;
            let declared = analysis.declared(rows, &mut remaining_output)?;
            output.push(json!({"seat":seat_name,"name":name,"layout":layout,"declared":declared,"native":native_rows}));
        }
        let generation = format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&json!([
                    "lumen-shortcut-layout-v1",
                    session,
                    scope,
                    fingerprints,
                    registry
                ]))
                .map_err(|_| "Keyboard generation unavailable")?
            )
        );
        Ok(
            json!({"version":1,"available":true,"generation":generation,"activeMode":mode,"seats":output,
                    "diagnostics":diagnostics,"commandIdentityVerified":false}),
        )
    }

    fn prepare<'a>(&mut self, seat: &'a Value) -> Result<(&'a str, &'a str, u32, String), String> {
        let native = &seat["lumen_shortcut_layout"];
        if native["version"] != 1 || native["available"] != true {
            return Err("Current native keyboard layout unavailable".into());
        }
        let name = text(native, "name", 256)?;
        let seat_name = text(seat, "name", 128)?;
        let map = native["keymap"]
            .as_str()
            .filter(|s| s.len() <= 128 * 1024)
            .ok_or("Keyboard map exceeds limits")?;
        let layout = number(&native["layout"], 7)?;
        let indexes = native["modifierIndexes"]
            .as_array()
            .filter(|v| v.len() == 8)
            .ok_or("Keyboard indexes unavailable")?
            .iter()
            .map(|v| number(v, u32::MAX as u64))
            .collect::<Result<Vec<_>, _>>()?;
        let cache_key = format!(
            "{:x}",
            Sha256::digest(format!("{map}\0{layout}\0{indexes:?}"))
        );
        if !self.cache.contains_key(&cache_key) {
            if self.cache.len() >= 16 {
                self.cache.clear()
            }
            self.cache
                .insert(cache_key.clone(), Model::new(map, layout, &indexes)?);
        }
        Ok((seat_name, name, layout, cache_key))
    }
}
