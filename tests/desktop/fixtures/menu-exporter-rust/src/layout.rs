use super::*;
fn value<T: Into<Value<'static>>>(input: T) -> OwnedValue {
    OwnedValue::try_from(input.into()).expect("menu variant")
}

fn node(id: i32, label: &str, children: Option<Vec<OwnedValue>>, disabled: bool) -> Node {
    let mut properties = HashMap::from([
        ("label".to_owned(), value(label.to_owned())),
        ("enabled".to_owned(), OwnedValue::from(!disabled)),
        ("visible".to_owned(), OwnedValue::from(true)),
    ]);
    if children.is_some() {
        properties.insert("children-display".to_owned(), value("submenu".to_owned()));
    }
    (id, properties, children.unwrap_or_default())
}

fn variant_node(node: Node) -> OwnedValue {
    value(node)
}

fn file_heading(disabled: bool) -> OwnedValue {
    let shortcut = value(vec![vec!["Control".to_owned(), "K".to_owned()]]);
    let unavailable = {
        let mut item = node(11, "Unavailable", None, true);
        item.1.insert("enabled".to_owned(), OwnedValue::from(false));
        variant_node(item)
    };
    let separator = {
        let mut item = node(12, "", None, false);
        item.1
            .insert("type".to_owned(), value("separator".to_owned()));
        variant_node(item)
    };
    let checked = {
        let mut item = node(13, "Checked Command", None, disabled);
        item.1
            .insert("toggle-type".to_owned(), value("checkmark".to_owned()));
        item.1
            .insert("toggle-state".to_owned(), OwnedValue::from(1_i32));
        item.1.insert(
            "shortcut".to_owned(),
            shortcut.try_clone().expect("shortcut clone"),
        );
        variant_node(item)
    };
    let nested = variant_node(node(
        14,
        "Nested",
        Some(vec![{
            let mut deep = node(141, "Deep Command", None, false);
            deep.1.insert("shortcut".to_owned(), shortcut);
            variant_node(deep)
        }]),
        false,
    ));
    variant_node(node(
        10,
        "_File",
        Some(vec![unavailable, separator, checked, nested]),
        false,
    ))
}

pub(super) fn layout(disabled: bool) -> Node {
    let mut headings = vec![
        file_heading(disabled),
        variant_node(node(15, "Disabled Heading", Some(vec![]), true)),
        variant_node(node(
            20,
            "_Edit",
            Some(vec![variant_node(node(21, "Edit Command", None, false))]),
            false,
        )),
    ];
    for index in 0..8 {
        headings.push(variant_node(node(
            30 + index,
            &format!("Additional Heading {}", index + 1),
            Some(vec![variant_node(node(
                300 + index,
                &format!("Additional Command {}", index + 1),
                None,
                false,
            ))]),
            false,
        )));
    }
    node(0, "", Some(headings), false)
}

#[test]
fn headings_and_nested_actions_survive_state_changes() {
    for disabled in [false, true] {
        let (id, _, headings) = layout(disabled);
        assert_eq!(id, 0);
        assert_eq!(headings.len(), 11);
        let (id, _, commands) = Node::try_from(headings.into_iter().next().unwrap()).unwrap();
        assert_eq!(id, 10);
        assert_eq!(commands.len(), 4);
        let mut commands = commands.into_iter().skip(2);
        let (id, props, _) = Node::try_from(commands.next().unwrap()).unwrap();
        assert_eq!(id, 13);
        assert_eq!(bool::try_from(&props["enabled"]).unwrap(), !disabled);
        let (_, _, nested) = Node::try_from(commands.next().unwrap()).unwrap();
        let (id, _, _) = Node::try_from(nested.into_iter().next().unwrap()).unwrap();
        assert_eq!(id, 141);
    }
}
