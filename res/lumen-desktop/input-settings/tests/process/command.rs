use super::{State, Value, json};

pub(super) fn apply(data: &mut State, payload: Vec<u8>) -> Value {
    let raw = String::from_utf8(payload).unwrap();
    let mut tokens: Vec<_> = raw.split_whitespace().map(str::to_owned).collect();
    assert_eq!(tokens.len(), 4);
    assert_eq!(tokens[0], "input");
    tokens[1] = serde_json::from_str(&tokens[1]).unwrap();
    assert!(!["*", "type:keyboard", "type:pointer", "type:touchpad"].contains(&tokens[1].as_str()));
    data.actions.push(tokens[1..].to_vec());
    for device in &mut data.devices {
        if device["identifier"] != tokens[1] {
            continue;
        }
        let field = if tokens[2] == "pointer_accel" {
            "accel_speed"
        } else {
            &tokens[2]
        };
        if ["repeat_rate", "repeat_delay"].contains(&tokens[2].as_str()) {
            device[field] = json!(tokens[3].parse::<u32>().unwrap());
        } else if tokens[2] == "scroll_factor" {
            device[field] = json!(tokens[3].parse::<f64>().unwrap());
        } else if tokens[2] == "pointer_accel" {
            device["libinput"][field] = json!(tokens[3].parse::<f64>().unwrap());
        } else {
            device["libinput"][field] = json!(tokens[3]);
        }
    }
    json!([{"success":true}])
}
