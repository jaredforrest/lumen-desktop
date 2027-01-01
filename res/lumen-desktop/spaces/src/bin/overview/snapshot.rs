use super::{Policy, Result, Value, endpoint, json, membership, membership_windows, run};
pub(super) fn snapshot(model: &Policy, include_overview: bool) -> Result<Value> {
    let tree = run(&["-t", "get_tree"])?;
    let epoch = endpoint()?;
    let native = membership_windows(&tree);
    let mut view = Snapshot {
        include_overview,
        native: &native,
        model,
        epoch: &epoch,
        rows: Vec::new(),
    };
    view.walk(&tree, "", "");
    let workspaces = run(&["-t", "get_workspaces"])?;
    let outputs = run(&["-t", "get_outputs"])?;
    let labels=outputs.as_array().into_iter().flatten().enumerate().filter(|(_,o)|o["active"]==true).map(|(i,o)|{
        json!({"name":o["name"],"label":o["model"].as_str().filter(|model|!model.is_empty()&&*model!="Unknown").map(
                    str::to_owned).unwrap_or_else(||format!("Display {}",i+1))})
    }).collect::<Vec<_>>();
    Ok(
        json!({"windowGroups":tree["window_groups"],"windows":view.rows,"workspaces":workspaces,"outputs":labels}),
    )
}
struct Snapshot<'a> {
    include_overview: bool,
    native: &'a [Value],
    model: &'a Policy,
    epoch: &'a str,
    rows: Vec<Value>,
}
struct Label<'a> {
    app: &'a str,
    title: &'a str,
    group: &'a str,
}

impl Snapshot<'_> {
    fn walk(&mut self, node: &Value, workspace: &str, output: &str) {
        let workspace = if node["type"] == "workspace" {
            node["name"].as_str().unwrap_or(workspace)
        } else {
            workspace
        };
        let output = if node["type"] == "output" {
            node["name"].as_str().unwrap_or(output)
        } else {
            output
        };
        if node["pid"].as_u64().is_some_and(|pid| pid > 0)
            && matches!(node["type"].as_str(), Some("con" | "floating_con"))
        {
            self.describe(node, workspace, output);
        }
        for kind in ["nodes", "floating_nodes"] {
            if let Some(children) = node[kind].as_array() {
                for child in children {
                    self.walk(child, workspace, output);
                }
            }
        }
    }
    fn describe(&mut self, node: &Value, workspace: &str, output: &str) {
        let app = node["app_id"]
            .as_str()
            .filter(|v| !v.is_empty())
            .or_else(|| node["window_properties"]["class"].as_str())
            .unwrap_or("Application");
        let title = node["name"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or(app);
        let group = if app == "org.quickshell" && title.starts_with("Files") {
            "Files"
        } else if app == "org.quickshell" {
            title
        } else {
            app
        };
        if self.include_overview || !(app == "org.quickshell" && node["name"] == "Window Overview")
        {
            self.append(node, workspace, output, Label { app, title, group });
        }
    }
    fn append(&mut self, node: &Value, workspace: &str, output: &str, label: Label<'_>) {
        let Label { app, title, group } = label;
        let native_node = self.native.iter().find(|item| item["id"] == node["id"]);
        let relation = &node["lumen_relationships"];
        let pair = &node["lumen_pair"];
        let state = &node["lumen_state"];
        let restores = state["restore_workspaces"]
            .as_array()
            .cloned()
            .unwrap_or_else(|| vec![state["restore_workspace"].clone()]);
        let membership = native_node
            .map(|item| membership(self.model, item, self.epoch))
            .unwrap_or(json!({"status":"unassigned"}));
        let placement = lumen_window_policy::projection::parse(node);
        let all_desktops = placement
            .as_ref()
            .is_ok_and(|p| p.as_ref().is_some_and(|p| p.enabled));
        let (effective_workspace, effective_output, projected, scope_error) = match placement {
            Ok(Some(p)) if p.enabled && p.supported => (
                p.effective_workspace.map(|p| p.name),
                p.effective_output.map(|p| p.name),
                p.projected,
                false,
            ),
            Ok(Some(p)) if p.enabled => (None, None, false, true),
            Ok(_) => (
                Some(workspace.to_owned()),
                Some(output.to_owned()),
                false,
                false,
            ),
            Err(_) => (None, None, false, true),
        };
        self.rows.push(json!({"groupSource":node["app_id"].is_string()&&node["sticky"]!=true&&
                relation["parent_supported"]==true&&relation["parent"].is_null()&&workspace!="__i3_scratch",
                    "id":node["id"],"pid":node["pid"],"app":app,"application":Policy::application(node),"group":group,
                        "title":title,"workspace":workspace,"output":output,
                    "effectiveWorkspace":effective_workspace,"effectiveOutput":effective_output,"projected":projected,
                        "allDesktops":all_desktops,"projectionScopeUnavailable":scope_error,
                    "focused":node["focused"].as_bool().unwrap_or(false),
                        "fullscreen":node["fullscreen_mode"].as_i64().unwrap_or(0),
                        "paired":!pair["id"].is_null()||pair["survivor"]==true,
                    "pairRestore":pair["restore_workspace"],"restores":restores,"allDesktopMembership":membership,
                        "assignmentGrouped":native_node.is_some_and(|item|item["_grouped"]==true),
                        "assignmentAllBlocked":native_node.is_some_and(
                        lumen_spaces::projection::grouped_assignment_blocked)}));
    }
}
