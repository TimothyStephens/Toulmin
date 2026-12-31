//! The 11.15 action file (item 19a), the gate A half: the shape, and a
//! `claim.review` item in full. A `draft.promote` or `run.approve` item is
//! read as its `op` alone, its shape being gate B's ("Items held back from
//! gate A"), so the Core can answer `E8102`; any other `op` is `E8103`.
//!
//! `tm apply` (the Core's `apply.rs`) and gate D's `viewer.confirm_action`
//! read the file through this module and pass its code through.

use serde_json::{Map, Value};

use crate::errors::{Code, Error, ptr};
use crate::id::{ClaimRef, EventId};
use crate::schema::{self, Codes};
use crate::{canonical, version};

/// The most items one action file holds, and the longest `note`: a review
/// round's size, so one file cannot become one giant batch or event (see
/// docs/decisions.md, "2026-12-26 security findings of the probe
/// campaign").
pub const MAX_ITEMS: usize = 1000;
/// See [`MAX_ITEMS`].
pub const MAX_NOTE_CHARS: usize = 4000;

/// Every shape fault is `E8103` malformed action file, with `field` at the
/// member (11.15).
const CODES: Codes = Codes {
    missing: Code::E8103,
    wrong_type: Code::E8103,
};

/// The 11.15 ops.
pub const OPS: &[&str] = &["draft.promote", "run.approve", "claim.review"];

/// The ops whose items gate A reads as their `op` alone (gate B's shapes).
pub const HELD_BACK_OPS: &[&str] = &["draft.promote", "run.approve"];

/// A `claim.review` item's `outcome` values (11.16 `claim.reviewed`).
pub const REVIEW_OUTCOMES: &[&str] = &["confirmed", "disputed", "question"];

/// One item of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// `{"op":"claim.review","ref","revision","outcome","note"?}`: a review
    /// made against `revision`.
    ClaimReview {
        /// The claim.
        claim_ref: ClaimRef,
        /// The revision the review was made against.
        revision: EventId,
        /// One of [`REVIEW_OUTCOMES`].
        outcome: String,
        /// The reviewer's note, if any.
        note: Option<String>,
    },
    /// A `draft.promote` or `run.approve` item: an 11.15 op whose shape
    /// arrives with gate B; carried as its `op` so the Core can refuse it
    /// with `E8102` in a gate that does not apply it.
    HeldBack {
        /// `draft.promote` or `run.approve`.
        op: String,
    },
}

impl Item {
    /// The item's `op`.
    #[must_use]
    pub fn op(&self) -> &str {
        match self {
            Item::ClaimReview { .. } => "claim.review",
            Item::HeldBack { op } => op,
        }
    }
}

/// A validated action file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionFile {
    /// `exported_at`, as written.
    pub exported_at: String,
    /// The chain head the view was exported at.
    pub chain_head: EventId,
    /// The items, in file order.
    pub items: Vec<Item>,
}

impl ActionFile {
    /// Read a file's bytes: I-JSON (11.1), then the shape.
    ///
    /// # Errors
    /// `E1003` not I-JSON; `E1001` a float or out-of-range number; `E8103`
    /// with `field` at the first member that is not of 11.15's shape.
    pub fn from_bytes(bytes: &[u8]) -> Result<ActionFile, Error> {
        let v = canonical::parse_bytes(bytes)?;
        ActionFile::from_json(&v)
    }

    /// Check the shape of a parsed document.
    ///
    /// # Errors
    /// `E8103` with `field` at the first member that is not of 11.15's
    /// shape, or at the item that is not a well-formed instance of its
    /// `op`.
    pub fn from_json(v: &Value) -> Result<ActionFile, Error> {
        let m = schema::object(v, "", CODES, "an action file")?;
        schema::keys(
            m,
            "",
            &["actions", "exported_at", "chain_head", "items"],
            &[],
            CODES,
        )?;
        match m["actions"].as_u64() {
            Some(version::ACTIONS) => {}
            Some(n) => {
                return Err(Error::at(
                    Code::E8103,
                    "/actions",
                    format!("unknown action file version {n}"),
                ));
            }
            None => {
                return Err(Error::at(
                    Code::E8103,
                    "/actions",
                    "`actions` is an integer",
                ));
            }
        }
        let exported_at = schema::nonempty_string(m, "exported_at", "", CODES)?.to_owned();
        if !crate::events::is_at(&exported_at) {
            return Err(Error::at(
                Code::E8103,
                "/exported_at",
                "`exported_at` is a time YYYY-MM-DDTHH:MM:SSZ",
            ));
        }
        let chain_head = EventId::parse(schema::string(m, "chain_head", "", CODES)?)
            .ok_or_else(|| Error::at(Code::E8103, "/chain_head", "`chain_head` is an event ID"))?;
        if m["items"].as_array().is_some_and(|l| l.len() > MAX_ITEMS) {
            return Err(Error::at(
                Code::E8103,
                "/items",
                format!("an action file holds at most {MAX_ITEMS} items"),
            ));
        }
        let Some(list) = m["items"].as_array() else {
            return Err(Error::at(Code::E8103, "/items", "`items` is a list"));
        };
        let mut items = Vec::with_capacity(list.len());
        for (i, item) in list.iter().enumerate() {
            items.push(read_item(item, &ptr("/items", i))?);
        }
        Ok(ActionFile {
            exported_at,
            chain_head,
            items,
        })
    }
}

fn read_item(v: &Value, at: &str) -> Result<Item, Error> {
    let m = schema::object(v, at, CODES, "an item")?;
    let op = schema::choice(m, "op", at, OPS, CODES)?;
    if HELD_BACK_OPS.contains(&op) {
        return Ok(Item::HeldBack { op: op.to_owned() });
    }
    read_review(m, at)
}

fn read_review(m: &Map<String, Value>, at: &str) -> Result<Item, Error> {
    schema::keys(
        m,
        at,
        &["op", "ref", "revision", "outcome"],
        &["note"],
        CODES,
    )?;
    let claim_ref = ClaimRef::parse(schema::string(m, "ref", at, CODES)?)
        .ok_or_else(|| Error::at(Code::E8103, ptr(at, "ref"), "`ref` is a claim ref"))?;
    let revision = EventId::parse(schema::string(m, "revision", at, CODES)?).ok_or_else(|| {
        Error::at(
            Code::E8103,
            ptr(at, "revision"),
            "`revision` is an event ID",
        )
    })?;
    let outcome = schema::choice(m, "outcome", at, REVIEW_OUTCOMES, CODES)?.to_owned();
    let note = match m.get("note") {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => {
            return Err(Error::at(
                Code::E8103,
                ptr(at, "note"),
                "`note` is a string",
            ));
        }
    };
    if note
        .as_ref()
        .is_some_and(|n| n.chars().count() > MAX_NOTE_CHARS)
    {
        return Err(Error::at(
            Code::E8103,
            ptr(at, "note"),
            format!("`note` is at most {MAX_NOTE_CHARS} characters"),
        ));
    }
    Ok(Item::ClaimReview {
        claim_ref,
        revision,
        outcome,
        note,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use serde_json::json;

    use super::*;

    const ID: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000001";
    const AT: &str = "2026-11-28T10:00:00Z";

    fn file(items: Value) -> Value {
        let mut v = json!({"actions": 1, "exported_at": AT, "chain_head": ID});
        v["items"] = items;
        v
    }

    fn field_of(v: &Value) -> (Code, String) {
        let e = ActionFile::from_json(v).unwrap_err();
        (e.code, e.field.unwrap_or_default())
    }

    #[test]
    fn a_review_item_reads_in_full() {
        let f = ActionFile::from_json(&file(json!([
            {"op": "claim.review", "ref": "C3", "revision": ID, "outcome": "disputed", "note": "see table 2"},
            {"op": "claim.review", "ref": "S4.12", "revision": ID, "outcome": "confirmed"}
        ])))
        .unwrap();
        assert_eq!(f.exported_at, AT);
        assert_eq!(f.chain_head.as_str(), ID);
        assert_eq!(f.items.len(), 2);
        assert_eq!(
            f.items[0],
            Item::ClaimReview {
                claim_ref: ClaimRef::parse("C3").unwrap(),
                revision: EventId::parse(ID).unwrap(),
                outcome: "disputed".into(),
                note: Some("see table 2".into()),
            }
        );
        assert_eq!(f.items[1].op(), "claim.review");
    }

    #[test]
    fn held_back_ops_are_read_as_their_op_alone() {
        let f = ActionFile::from_json(&file(json!([
            {"op": "draft.promote", "targets": ["S4.12@x"], "allow_unapproved": false},
            {"op": "run.approve", "code_version": "whatever"}
        ])))
        .unwrap();
        assert_eq!(
            f.items,
            vec![
                Item::HeldBack {
                    op: "draft.promote".into()
                },
                Item::HeldBack {
                    op: "run.approve".into()
                }
            ]
        );
    }

    #[test]
    fn every_shape_fault_is_e8103_at_its_member() {
        let cases: Vec<(Value, &str)> = vec![
            (json!([]), ""),
            (
                json!({"exported_at": AT, "chain_head": ID, "items": []}),
                "/actions",
            ),
            (
                json!({"actions": 2, "exported_at": AT, "chain_head": ID, "items": []}),
                "/actions",
            ),
            (
                json!({"actions": 1, "exported_at": "", "chain_head": ID, "items": []}),
                "/exported_at",
            ),
            (
                json!({"actions": 1, "exported_at": "x", "chain_head": ID, "items": []}),
                "/exported_at",
            ),
            (
                json!({"actions": 1, "exported_at": AT, "chain_head": "abc", "items": []}),
                "/chain_head",
            ),
            (
                json!({"actions": 1, "exported_at": AT, "chain_head": ID, "items": {}}),
                "/items",
            ),
            (
                json!({"actions": 1, "exported_at": AT, "chain_head": ID, "items": [], "extra": 1}),
                "/extra",
            ),
            (file(json!([{"op": "session.start"}])), "/items/0/op"),
            (file(json!([{"ref": "C1"}])), "/items/0/op"),
            (
                file(json!([{"op": "claim.review", "ref": "C1", "outcome": "confirmed"}])),
                "/items/0/revision",
            ),
            (
                file(
                    json!([{"op": "claim.review", "ref": "nope", "revision": ID, "outcome": "confirmed"}]),
                ),
                "/items/0/ref",
            ),
            (
                file(
                    json!([{"op": "claim.review", "ref": "C1", "revision": "x", "outcome": "confirmed"}]),
                ),
                "/items/0/revision",
            ),
            (
                file(
                    json!([{"op": "claim.review", "ref": "C1", "revision": ID, "outcome": "maybe"}]),
                ),
                "/items/0/outcome",
            ),
            (
                file(
                    json!([{"op": "claim.review", "ref": "C1", "revision": ID, "outcome": "confirmed", "note": 3}]),
                ),
                "/items/0/note",
            ),
            (
                file(
                    json!([{"op": "claim.review", "ref": "C1", "revision": ID, "outcome": "confirmed", "targets": []}]),
                ),
                "/items/0/targets",
            ),
            (file(json!([1])), "/items/0"),
        ];
        for (v, field) in cases {
            assert_eq!(field_of(&v), (Code::E8103, field.to_owned()), "{v}");
        }
    }

    // The limits are not in 11.15 and the Python reference does not hold
    // them, so they are pinned here and not in conformance/formats (see
    // docs/decisions.md, "2026-12-31 the action-file limits leave the
    // conformance suite").
    #[test]
    fn the_limits_are_e8103_at_their_member_and_the_bounds_are_accepted() {
        let review = |note: Option<&str>| {
            let mut m =
                json!({"op": "claim.review", "ref": "C3", "revision": ID, "outcome": "confirmed"});
            if let Some(n) = note {
                m["note"] = json!(n);
            }
            m
        };
        let at_cap = file(Value::Array(vec![review(None); MAX_ITEMS]));
        assert_eq!(
            ActionFile::from_json(&at_cap).unwrap().items.len(),
            MAX_ITEMS
        );
        let over = file(Value::Array(vec![review(None); MAX_ITEMS + 1]));
        assert_eq!(field_of(&over), (Code::E8103, "/items".to_owned()));

        let longest = "\u{e9}".repeat(MAX_NOTE_CHARS);
        let f = ActionFile::from_json(&file(json!([review(Some(&longest))]))).unwrap();
        assert!(matches!(
            &f.items[0],
            Item::ClaimReview { note: Some(n), .. } if n.chars().count() == MAX_NOTE_CHARS
        ));
        let longer = "\u{e9}".repeat(MAX_NOTE_CHARS + 1);
        assert_eq!(
            field_of(&file(json!([review(Some(&longer))]))),
            (Code::E8103, "/items/0/note".to_owned())
        );

        let mut v = file(json!([review(None)]));
        v["exported_at"] = json!("2026-12-26T00:00:00Z\u{1b}[3A\u{1b}[J");
        assert_eq!(field_of(&v), (Code::E8103, "/exported_at".to_owned()));
    }

    #[test]
    fn bytes_that_are_not_i_json_keep_the_formats_codes() {
        let e = ActionFile::from_bytes(b"{\"actions\": 1,").unwrap_err();
        assert_eq!(e.code, Code::E1003);
        let e = ActionFile::from_bytes(b"{\"actions\": 1.0}").unwrap_err();
        assert_eq!(e.code, Code::E1001);
        let text = serde_json::to_string(&file(json!([]))).unwrap();
        assert_eq!(
            ActionFile::from_bytes(text.as_bytes()).unwrap().items,
            Vec::<Item>::new()
        );
    }
}
