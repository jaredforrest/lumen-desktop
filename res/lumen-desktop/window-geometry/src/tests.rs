use super::*;
#[test]
fn projected_fit_uses_effective_area_without_rewriting_origin() {
    let projection = json!({"version":1,"enabled":true,"supported":true,"reason":null,"revision":"1","projected":true,
            "origin_workspace":{"id":"1","name":"origin"},"origin_output":{"id":"4","name":"display"},
            "effective_workspace":{"id":"2","name":"current"},"effective_output":{"id":"4","name":"display"}});
    let tree = json!({"nodes":[{"type":"workspace","id":1,"name":"origin",
                "rect":{"x":0,"y":0,"width":1000,"height":800},
                "floating_nodes":[{"type":"floating_con","id":3,"pid":42,"app_id":"A","name":"B",
                "lumen_all_desktops":projection}]},{"type":"workspace","id":2,"name":"current",
                "rect":{"x":0,"y":0,"width":700,"height":600}}]});
    let row = exact(&tree, "A", "B", 42, 3).unwrap();
    assert_eq!(row.workspace.as_ref().unwrap()["id"], 1);
    assert_eq!(row.presentation_workspace.as_ref().unwrap()["id"], 2);
    assert_eq!(fingerprint(&tree, &row).unwrap()["area"]["workspace"], 1);
    let refused = fit(&row, (600, 400), (100, 100), None).unwrap();
    assert_eq!(refused.0["supported"], false);
    assert_eq!(
        refused.0["reason"],
        "Projected work-area fitting is unavailable"
    );
    assert!(refused.1.is_none());
    let mut stale = tree.clone();
    stale["nodes"][1]["id"] = json!(9);
    assert!(exact(&stale, "A", "B", 42, 3).is_err());
}
#[test]
fn fit_uses_exact_qualified_identity() {
    let workspace = json!({"name":"1","rect":{"x":0,"y":0,"width":1000,"height":700}});
    let node = json!({"type":"floating_con","id":7,"pid":11,"app_id":"org.example.\"Quoted\"","name":"A\\B",
            "scratchpad_state":"none","rect":{"x":900,"y":650,"width":500,"height":300},
            "window_rect":{"x":0,"y":0,"width":480,"height":270},"deco_rect":{"height":10}});
    let row = Row {
        node,
        workspace: Some(workspace),
        presentation_workspace: None,
        floating: true,
    };
    let (result, command) = fit(&row, (600, 400), (100, 100), None).unwrap();
    assert_eq!(result["changed"], true);
    let command = command.unwrap();
    assert!(command.contains("con_id=7 pid=11"));
    assert!(command.contains("\\x{22}"));
    assert!(command.contains("move position center"));
    assert!(
        preferred(&row, 640, 440)
            .unwrap()
            .contains("preferred-size 640 440")
    );
}
#[test]
fn ambiguous_or_tiled_windows_fail_closed() {
    let tree = json!({"type":"root","nodes":[{"type":"con","pid":9,"app_id":"A","name":"B","id":1},
                {"type":"con","pid":9,"app_id":"A","name":"B","id":2}]});
    assert!(exact(&tree, "A", "B", 9, 0).is_err());
    let row = Row {
        node: json!({"type":"con"}),
        workspace: None,
        presentation_workspace: None,
        floating: false,
    };
    assert_eq!(
        fit(&row, (100, 100), (1, 1), None).unwrap().0["supported"],
        false
    );
}
#[test]
fn native_padding_margins_and_minimum_are_explicit() {
    let workspace = json!({"name":"1","rect":{"x":0,"y":28,"width":960,"height":692}});
    let node = json!({"type":"floating_con","id":5,"pid":42,"app_id":"org.quickshell","name":"Settings",
            "scratchpad_state":"none","rect":{"x":50,"y":100,"width":792,"height":521},
            "window_rect":{"x":1,"y":0,"width":790,"height":520},"deco_rect":{"height":32}});
    let mut row = Row {
        node,
        workspace: Some(workspace),
        presentation_workspace: None,
        floating: true,
    };
    let (result, command) = fit(&row, (928, 570), (480, 320), None).unwrap();
    assert_eq!(result["changed"], false);
    assert!(command.is_none());
    assert_eq!(result["paddingWidth"], 2);
    assert_eq!(result["paddingHeight"], 33);
    row.node["rect"]["width"] = json!(1202);
    row.node["rect"]["height"] = json!(901);
    row.node["window_rect"]["width"] = json!(1200);
    row.node["window_rect"]["height"] = json!(900);
    let (result, command) = fit(&row, (928, 570), (480, 320), None).unwrap();
    assert_eq!(
        (
            result["clientWidth"].as_i64(),
            result["clientHeight"].as_i64()
        ),
        (Some(926), Some(537))
    );
    assert!(
        command
            .unwrap()
            .contains("resize set width 928 px height 570 px")
    );
    row.workspace.as_mut().unwrap()["rect"]["height"] = json!(300);
    assert_eq!(
        fit(&row, (928, 570), (480, 320), None).unwrap().0["supported"],
        false
    );
    row.workspace.as_mut().unwrap()["rect"]["height"] = json!(560);
    row.workspace.as_mut().unwrap()["rect"]["width"] = json!(800);
    let (result, _) = fit(&row, (1888, 1340), (480, 320), Some((32, 100))).unwrap();
    assert_eq!(result["outerWidth"], 768);
    assert_eq!(result["outerHeight"], 460);
}
