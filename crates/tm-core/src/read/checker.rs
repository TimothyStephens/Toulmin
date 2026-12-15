//! `checker.preview_steps` and `checker.describe_steps` (section 10; item
//! 78): per-step outputs and counts over the cited tables without
//! recording anything, and the plain-language descriptions (count-free,
//! since no table is read) with the validation result.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use tm_checker::{InputTable, Request, run};
use tm_formats::id::VersionHandle;
use tm_formats::steps::{Op, Steps, TableSchema};
use tm_formats::typed_value::TypedValue;

use crate::ops::{Core, citable, pinned_table, spec_of};
use crate::{Code, Error, Result};

/// The versions a steps object names, by table name.
fn named_versions(steps: &Value) -> Result<BTreeMap<String, VersionHandle>> {
    let mut out = BTreeMap::new();
    let tables = steps
        .get("tables")
        .and_then(Value::as_object)
        .ok_or_else(|| Error::at(Code::E6002, "/tables", "`tables` is an object"))?;
    for (name, h) in tables {
        let v = h.as_str().and_then(VersionHandle::parse).ok_or_else(|| {
            Error::at(
                Code::E6004,
                format!("/tables/{name}"),
                format!("{h} is not a version handle"),
            )
        })?;
        out.insert(name.clone(), v);
    }
    Ok(out)
}

/// `checker.preview_steps`: run the steps over the cited tables and
/// return every step's table capped at `limit`, with its true row count,
/// and the Checker's error if one stopped the run; nothing is recorded.
/// The Checker's request needs an assertion, so a `count >= 0` stands in;
/// its result is neither returned nor stored, and no verdict is returned.
///
/// # Errors
/// `E6001` a version not citable or without a spec; `E3203` a version
/// whose pinned bytes are unavailable (item 48: the parse cache is not
/// read for it); the parser's codes; `Error::Index`.
pub fn preview_steps(core: &mut Core, steps: &Value, limit: Option<usize>) -> Result<Value> {
    let versions = named_versions(steps)?;
    let mut tables = BTreeMap::new();
    let rows = {
        let mut tx = core.tx()?;
        let mut rows = Vec::new();
        for (name, v) in &versions {
            rows.push((name.clone(), *v, citable(&mut tx, v)?));
        }
        tx.rollback()?;
        rows
    };
    for (name, v, (file, row)) in rows {
        let (batch, spec, _) = pinned_table(core, &file.identity, &row)?;
        tables.insert(
            name,
            InputTable {
                handle: v.to_string(),
                spec,
                batch,
            },
        );
    }
    let limit = limit.unwrap_or_else(|| core.settings.rows_per_page());
    let assertion =
        json!({"assert": 1, "kind": "count", "op": "ge", "expected": {"t": "int", "v": "0"}});
    let settings = core.engine_settings();
    let req = Request {
        tables: &tables,
        steps: Some(steps),
        assertion: &assertion,
        citations: &[],
        settings: &settings,
        limit,
    };
    let result = run(&req);
    let rows_json = |rows: &[Vec<TypedValue>]| -> Vec<Value> {
        rows.iter()
            .map(|r| Value::Array(r.iter().map(TypedValue::to_json).collect()))
            .collect()
    };
    Ok(json!({
        "steps": result.steps.iter().enumerate().map(|(i, s)| json!({
            "step": i,
            "op": s.op,
            "description": s.description,
            "columns": s.columns.iter().map(|(n, t)| json!({"name": n, "type": t.as_str()})).collect::<Vec<_>>(),
            "key": s.key,
            "rows": rows_json(&s.rows),
            "row_count": s.row_count,
        })).collect::<Vec<_>>(),
        "error": result.verdict.error.as_ref().map(|e| json!({"code": e.code.as_str(), "field": e.field, "message": e.message})),
        "limit": limit,
    }))
}

/// The key of each op's input table (11.18.4's `{key}`), as the run passes
/// it: the `from` table's key, which a `group` replaces with its `by` tuple
/// for the ops after it (11.18.2 `group`, Key mapping); every other op
/// keeps its input key (a `join`'s output key is the left key).
fn input_keys(from_key: &[String], ops: &[Op]) -> Vec<Vec<String>> {
    let mut key = from_key.to_vec();
    let mut out = Vec::with_capacity(ops.len());
    for op in ops {
        out.push(key.clone());
        if let Op::Group { by, .. } = op {
            key.clone_from(by);
        }
    }
    out
}

/// `checker.describe_steps`: the validation result (the first 11.8 error
/// against the cited specs, or none) and one 11.18.4 description per op
/// in its count-free form (section 10): no table is read, so no count is
/// shown.
///
/// # Errors
/// `Error::Index`.
pub fn describe_steps(core: &mut Core, steps: &Value) -> Result<Value> {
    let parsed = match Steps::from_json(steps) {
        Ok(s) => s,
        Err(e) => {
            return Ok(
                json!({"valid": false, "error": e.to_json(), "descriptions": Vec::<String>::new()}),
            );
        }
    };
    let mut schemas = BTreeMap::new();
    let mut tx = core.index.begin()?;
    for (name, v) in &parsed.tables {
        if let Some((spec, _)) = spec_of(&mut tx, v.file)? {
            schemas.insert(name.clone(), TableSchema::from_spec(&spec));
        }
    }
    tx.rollback()?;
    let check = parsed.check(&schemas);
    let from_key: Vec<String> = schemas
        .get(&parsed.from)
        .map(|s| s.key.clone())
        .unwrap_or_default();
    let descriptions: Vec<String> = parsed
        .ops
        .iter()
        .zip(input_keys(&from_key, &parsed.ops))
        .map(|(op, key)| tm_checker::describe::describe_without_counts(op, &key))
        .collect();
    Ok(match check {
        Ok(_) => json!({"valid": true, "error": Value::Null, "descriptions": descriptions}),
        Err(e) => json!({"valid": false, "error": e.to_json(), "descriptions": descriptions}),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use serde_json::json;

    use super::*;

    /// m3 of the P7 core review: after a `group`, a `sort`'s tie-breaker is
    /// the `by` tuple, as the run describes it.
    #[test]
    fn a_group_changes_the_key_for_the_ops_after_it() {
        let steps = Steps::from_json(&json!({
            "steps": 1,
            "tables": {"samples": "F2@v1"},
            "from": "samples",
            "ops": [
                {"op": "sort", "v": 1, "by": [{"column": "batch", "dir": "asc"}], "missing": "last"},
                {"op": "group", "v": 1, "by": ["condition"],
                 "aggregates": [{"as": "n", "fn": "count", "column": "sample_id"}]},
                {"op": "sort", "v": 1, "by": [{"column": "n", "dir": "desc"}], "missing": "last"}
            ]
        }))
        .unwrap();
        let from_key = vec!["condition".to_owned(), "batch".to_owned()];
        let keys = input_keys(&from_key, &steps.ops);
        assert_eq!(keys[0], from_key);
        assert_eq!(keys[1], from_key);
        assert_eq!(keys[2], vec!["condition".to_owned()]);
        let described: Vec<String> = steps
            .ops
            .iter()
            .zip(&keys)
            .map(|(op, key)| tm_checker::describe::describe_without_counts(op, key))
            .collect();
        assert_eq!(
            described[0],
            "Sort by batch ascending (missing values placed last; ties broken by condition and batch)."
        );
        assert_eq!(
            described[2],
            "Sort by n descending (missing values placed last; ties broken by condition)."
        );
    }
}
