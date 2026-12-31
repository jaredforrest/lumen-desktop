use super::{Field, Value};
pub(super) const FIELDS: &[Field] = &[
    Field {
        key: "repeat_rate",
        label: "Key repeat rate",
        kind: "number",
        min: 0.0,
        max: 60.0,
        step: 1.0,
        types: &["keyboard"],
        source: "repeat_rate",
    },
    Field {
        key: "repeat_delay",
        label: "Key repeat delay (ms)",
        kind: "number",
        min: 100.0,
        max: 2000.0,
        step: 50.0,
        types: &["keyboard"],
        source: "repeat_delay",
    },
    Field {
        key: "pointer_accel",
        label: "Tracking speed",
        kind: "number",
        min: -1.0,
        max: 1.0,
        step: 0.1,
        types: &["pointer", "touchpad"],
        source: "accel_speed",
    },
    Field {
        key: "scroll_factor",
        label: "Scroll speed",
        kind: "number",
        min: 0.1,
        max: 5.0,
        step: 0.1,
        types: &["pointer", "touchpad"],
        source: "scroll_factor",
    },
    Field {
        key: "natural_scroll",
        label: "Natural scrolling",
        kind: "bool",
        min: 0.0,
        max: 0.0,
        step: 0.0,
        types: &["pointer", "touchpad"],
        source: "natural_scroll",
    },
    Field {
        key: "left_handed",
        label: "Swap primary and secondary buttons",
        kind: "bool",
        min: 0.0,
        max: 0.0,
        step: 0.0,
        types: &["pointer", "touchpad"],
        source: "left_handed",
    },
    Field {
        key: "tap",
        label: "Tap to click",
        kind: "bool",
        min: 0.0,
        max: 0.0,
        step: 0.0,
        types: &["touchpad"],
        source: "tap",
    },
    Field {
        key: "dwt",
        label: "Disable trackpad while typing",
        kind: "bool",
        min: 0.0,
        max: 0.0,
        step: 0.0,
        types: &["touchpad"],
        source: "dwt",
    },
];
pub(super) fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|field| field.key == key)
}

pub(super) fn valid(field: &Field, value: &Value) -> bool {
    if field.kind == "bool" {
        return value.is_boolean();
    }
    if value.is_boolean() {
        return false;
    }
    let Some(number) = value.as_f64() else {
        return false;
    };
    number.is_finite()
        && number >= field.min
        && number <= field.max
        && (!matches!(field.key, "repeat_rate" | "repeat_delay") || value.as_i64().is_some())
}
