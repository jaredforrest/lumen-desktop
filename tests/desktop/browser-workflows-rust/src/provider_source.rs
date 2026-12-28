//! Narrow pinned upstream API-contract diagnostic, not a provider repair.
#[cfg(test)]
mod tests {
    use std::fs;

    fn body<'a>(source: &'a str, signature: &str) -> &'a str {
        let rest = source
            .match_indices(signature)
            .find_map(|(index, _)| {
                let rest = &source[index + signature.len()..];
                let (declaration, body) = rest.split_once('{')?;
                (!declaration.contains(';')).then_some(body)
            })
            .expect("Pinned upstream function definition, not forward declaration");
        let mut depth = 1;
        for (index, character) in rest.char_indices() {
            match character {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return &rest[..index];
            }
        }
        panic!("Unterminated pinned upstream function")
    }

    fn accepted_responses<'a>(gtk: &'a str, header: &str) -> Vec<(&'a str, i32)> {
        let predicate = body(gtk, "is_stock_accept_response_id (gint response_id)");
        let expression = predicate
            .trim()
            .strip_prefix("return (")
            .unwrap()
            .strip_suffix(";")
            .unwrap()
            .strip_suffix(')')
            .unwrap();
        expression
            .split("||")
            .map(|clause| {
                let name = clause
                    .trim()
                    .strip_prefix("response_id == ")
                    .expect("Unsupported upstream predicate grammar");
                let value = header
                    .lines()
                    .find_map(|line| {
                        let (left, right) = line.split_once('=')?;
                        (left.trim() == name)
                            .then(|| right.trim().trim_end_matches(',').parse::<i32>().unwrap())
                    })
                    .expect("Pinned GTK response enum");
                (name, value)
            })
            .collect::<Vec<_>>()
    }
    #[test]
    fn pinned_direct_chooser_response_contract_is_incompatible() {
        let browser = fs::read_to_string(env!("LUMEN_BROWSER_GTK_SOURCE")).unwrap();
        let gtk = fs::read_to_string(env!("LUMEN_GTK_CHOOSER_SOURCE")).unwrap();
        let header = fs::read_to_string(env!("LUMEN_GTK_DIALOG_HEADER")).unwrap();
        let definition = browser
            .split_once("constexpr GtkResponseType kResponseTypeAccept =")
            .unwrap()
            .1
            .split_once(';')
            .unwrap()
            .0;
        let response: i32 = definition
            .trim()
            .strip_prefix("static_cast<GtkResponseType>(")
            .unwrap()
            .strip_suffix(')')
            .unwrap()
            .parse()
            .unwrap();
        let accepted = accepted_responses(&gtk, &header);
        assert_eq!(response, 0);
        assert!(
            !accepted.iter().any(|(_, value)| *value == response),
            "Provider source changed: reassess fallback acceptance instead of silently retaining the known diagnostic"
        );
        assert!(
            accepted
                .iter()
                .any(|(name, value)| *name == "GTK_RESPONSE_ACCEPT" && *value == -3)
        );
        let save = body(&browser, "SelectFileDialogLinuxGtk::CreateSaveAsDialog(");
        assert!(save.contains("GetSaveLabel(),\n      kResponseTypeAccept"));
        assert!(save.contains("gtk_file_chooser_set_do_overwrite_confirmation"));
        let callback = body(&gtk, "response_cb (GtkDialog *dialog,");
        assert!(callback.contains("is_stock_accept_response_id (response_id)"));
        assert!(callback.contains("_gtk_file_chooser_embed_should_respond"));
        // Replacing all IDs indiscriminately is not an accepted patch: the
        // browser deliberately avoids GTK's stock default-button selection.
        assert!(browser.contains("exploit where the user is instructed to hold Enter"));
    }
}
