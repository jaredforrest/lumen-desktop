use super::*;
use serde_json::json;
#[test]
fn captured_group_command_rejects_stale_and_injected_inputs() {
    let state = json!({"version":1,"revision":7,"enabled":true,"locked":false,"separate_displays":true,
            "groups":[{"id":1,"workspace":10,"selected":true,"recent":2,"suspended":false,
                "members":[{"id":101,"pid":501,"group_hidden":false}]},{"id":2,"workspace":10,"selected":false,
                "recent":1,"suspended":false,"members":[{"id":102,"pid":502,"group_hidden":true}]}]});
    let mut request = json!({"groupRevision":7,"groupId":1,"id":102,"pid":502,"groupAction":"add"});
    assert_eq!(
        command(&state, &request).unwrap(),
        "lumen_window groups 7 add 1 102 502"
    );
    request["id"] = json!("102; kill");
    assert!(command(&state, &request).is_err());
    request["id"] = json!(102);
    request["groupRevision"] = json!(6);
    assert!(command(&state, &request).is_err());
    request["groupRevision"] = json!(7);
    request["groupAction"] = json!("remove");
    assert!(command(&state, &request).is_err());
    request["groupAction"] = json!("off");
    assert_eq!(
        command(&state, &request).unwrap(),
        "lumen_window groups 7 off"
    );
}
