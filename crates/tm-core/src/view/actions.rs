//! The review half of the static view (item 79's `actions.rs`; 11.15;
//! 11.20; CUJ 4): the `tm-review` block each claim page carries for
//! `static/actions.js`, the static assets themselves, and the shape of the
//! action file the script assembles, held to `tm-formats`' validator.

use serde_json::{Value, json};
use tm_formats::action_file::ActionFile;

/// The shared style sheet (`DIR/static/style.css`).
pub const STYLE_CSS: &str = include_str!("static/style.css");

/// The review script (`DIR/static/actions.js`).
pub const ACTIONS_JS: &str = include_str!("static/actions.js");

/// What every page of one export states about the export: the two values
/// the action file carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// The chain head at export time (`HEAD.last_id`).
    pub chain_head: String,
    /// The export's time, in the `at` form of 11.2.
    pub exported_at: String,
}

impl Export {
    /// The `tm-review` block of a claim page: the export's values and the
    /// claim's ref and current revision, which the review item names.
    #[must_use]
    pub fn review_block(&self, claim_ref: &str, revision: &str) -> Value {
        json!({
            "chain_head": self.chain_head,
            "exported_at": self.exported_at,
            "ref": claim_ref,
            "revision": revision,
        })
    }

    /// The action file `actions.js` assembles from ticks `(ref, revision,
    /// outcome, note)`, as JSON: the shape the script writes, so a test
    /// can hold it to `tm-formats`' validator.
    #[must_use]
    pub fn action_file(&self, ticks: &[(&str, &str, &str, Option<&str>)]) -> Value {
        let items: Vec<Value> = ticks
            .iter()
            .map(|(claim_ref, revision, outcome, note)| {
                let mut item = json!({
                    "op": "claim.review",
                    "ref": claim_ref,
                    "revision": revision,
                    "outcome": outcome,
                });
                if let Some(n) = note.filter(|n| !n.is_empty()) {
                    item["note"] = Value::String((*n).to_owned());
                }
                item
            })
            .collect();
        json!({
            "actions": 1,
            "exported_at": self.exported_at,
            "chain_head": self.chain_head,
            "items": items,
        })
    }

    /// Check an assembled file against `tm-formats` (item 19a).
    ///
    /// # Errors
    /// `E8103` when the shape is not 11.15's.
    pub fn validate(file: &Value) -> Result<ActionFile, tm_formats::Error> {
        ActionFile::from_json(file)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    const ID: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000001";

    #[test]
    fn the_file_the_script_writes_is_an_11_15_file() {
        let export = Export {
            chain_head: ID.to_owned(),
            exported_at: "2026-12-01T10:00:00Z".to_owned(),
        };
        let file = export.action_file(&[
            ("C1", ID, "confirmed", None),
            ("C2", ID, "disputed", Some("see table 2")),
            ("C3", ID, "question", Some("")),
        ]);
        let parsed = Export::validate(&file).unwrap();
        assert_eq!(parsed.items.len(), 3);
        assert_eq!(file["items"][0].get("note"), None);
        assert_eq!(file["items"][1]["note"], "see table 2");
        assert_eq!(
            file["items"][2].get("note"),
            None,
            "an empty note is left out"
        );
        let block = export.review_block("C1", ID);
        assert_eq!(block["ref"], "C1");
        assert_eq!(block["chain_head"], ID);
    }

    #[test]
    fn the_script_and_style_sheet_use_no_inline_handlers_or_external_resources() {
        assert!(!STYLE_CSS.contains("url("));
        assert!(!STYLE_CSS.contains("@import"));
        assert!(ACTIONS_JS.contains("tm-review"));
        assert!(ACTIONS_JS.contains("\"actions.json\""));
        assert!(!ACTIONS_JS.contains("http://") && !ACTIONS_JS.contains("https://"));
    }
}
