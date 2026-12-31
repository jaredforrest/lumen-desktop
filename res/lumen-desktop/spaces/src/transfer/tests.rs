use super::*;
fn tree() -> Value {
    json!({"type":"root","id":1,"space_transfer_guard":3,"display_spaces":{"available":true,"session":"ab".repeat(16),
                "generation":"3"},"window_groups":{"locked":false,"enabled":false,"groups":[]},
            "nodes":[{"type":"output","id":2,"name":"HEADLESS-1",
                "nodes":[{"type":"workspace","id":4,"name":"one",
                "nodes":[{"type":"con","id":8,"pid":19,"shell":"xdg_shell","app_id":"org.example.Editor",
                "foreign_toplevel_identifier":"surface-a","sticky":false,"fullscreen_mode":0,
                "rect":{"x":3,"y":4,"width":320,"height":240},"lumen_relationships":{
                "version":1,"parent_supported":true,"parent":null,"modal":null},
                "lumen_pair":{"id":null,"survivor":false},"lumen_state":{"group_member":false,"group_hidden":false,
                "pair_owned":false,"hidden":false,"minimised":false,"filled":false,"desktop_hidden":false,
                "restore_workspace":null}}]}]}]})
}
fn ordinary_family_tree() -> Value {
    let mut family = tree();
    let root = &mut family["nodes"][0]["nodes"][0]["nodes"][0];
    root["floating"] = json!("user_on");
    let mut child = root.clone();
    child["id"] = json!(9);
    child["foreign_toplevel_identifier"] = json!("surface-child");
    child["lumen_relationships"]["parent"] = json!(8);
    child["rect"]["x"] = json!(21);
    family["nodes"][0]["nodes"][0]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(child);
    family
}
mod family;
mod fullscreen;
mod topology;
mod wire;
