use super::serialize;
use serde_json::json;

#[test]
fn nix_strings_keep_interpolation_literal() {
    let text = "${builtins.abort \"must not evaluate\"}\nQuotes: \" and \\ and é";
    let serialized = serialize(&json!({"menuShortcuts":{"1":{"app":text}}})).unwrap();
    assert!(serialized.contains("\\${builtins.abort"));
    assert!(serialized.contains("Quotes:"));
}

#[test]
fn control_characters_use_json_decoder() {
    let serialized = serialize(&json!({"x":"a\u{0001}b"})).unwrap();
    assert!(serialized.contains("builtins.fromJSON"));
}

#[test]
fn short_records_stay_together_without_collapsing_long_sections() {
    let settings = json!({
        "empty": {},
        "short": {"enabled": true, "delay": 20},
        "long": {"label": "x".repeat(100)},
    });
    let source = serialize(&settings).unwrap();
    assert!(source.contains(r#""empty" = { };"#));
    assert!(source.contains(r#""short" = { "delay" = 20; "enabled" = true; };"#));
    assert!(source.contains("\"long\" = {\n    \"label\""));
}
