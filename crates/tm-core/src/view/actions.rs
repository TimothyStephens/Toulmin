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

    /// The first `on<event>=` attribute or `.on<event> =` property in
    /// `text`, if any: the shape of an inline handler.
    fn inline_handler(text: &str) -> Option<&str> {
        let bytes = text.as_bytes();
        for (i, w) in bytes.windows(3).enumerate() {
            let starts = matches!(w[0], b' ' | b'.' | b'"' | b'\'') && &w[1..] == b"on";
            if !starts {
                continue;
            }
            let name_end = (i + 3..bytes.len())
                .find(|&j| !bytes[j].is_ascii_lowercase())
                .unwrap_or(bytes.len());
            let after = text[name_end..].trim_start();
            // Every DOM event name has at least four letters (`load`,
            // `blur`); fewer is a word such as `one` or `once`.
            if name_end >= i + 7 && after.starts_with('=') && !after.starts_with("==") {
                return Some(&text[i..name_end]);
            }
        }
        None
    }

    #[test]
    fn the_script_and_style_sheet_use_no_inline_handlers_or_external_resources() {
        assert!(!STYLE_CSS.contains("url("));
        assert!(!STYLE_CSS.contains("@import"));
        assert!(ACTIONS_JS.contains("tm-review"));
        assert!(ACTIONS_JS.contains("\"actions.json\""));
        assert!(!ACTIONS_JS.contains("http://") && !ACTIONS_JS.contains("https://"));
        // Handlers are attached with addEventListener; neither the script
        // nor any page template sets one inline.
        assert!(ACTIONS_JS.contains("addEventListener"));
        assert_eq!(inline_handler(ACTIONS_JS), None);
        assert!(!ACTIONS_JS.contains("setAttribute(\"on"));
        for (name, template) in [
            ("audit.html", include_str!("templates/audit.html")),
            ("claim.html", include_str!("templates/claim.html")),
            ("file.html", include_str!("templates/file.html")),
            ("flags.html", include_str!("templates/flags.html")),
            ("index.html", include_str!("templates/index.html")),
            ("report.html", include_str!("templates/report.html")),
        ] {
            assert_eq!(inline_handler(template), None, "{name}");
        }
        // The check sees what it looks for.
        assert_eq!(
            inline_handler(r#"<a href="x" onclick="y()">"#),
            Some(" onclick")
        );
        assert_eq!(inline_handler("b.onchange = f;"), Some(".onchange"));
        assert_eq!(inline_handler("if (x.on == 1) {}"), None);
        assert_eq!(inline_handler("var once = 1;"), None);
    }
}
