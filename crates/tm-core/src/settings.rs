//! The 11.19 settings table as a schema with validation (item 81), and the
//! resolved settings a command reads.
//!
//! Every setting is owner-set through `settings.set` and recorded by
//! `settings.changed`, whose `value` and `previous` are typed values
//! (11.6; a list-valued setting is a `list` of `str`). Unknown keys are
//! `E7001`; values failing validation are `E7002`. Gate A implements the
//! gate A rows; the others are accepted with their validation and read by
//! nothing until their gate.

use serde_json::{Value, json};
use tm_formats::typed_value::TypedValue;
use tm_fsfacts::manifest::{DEFAULT_IGNORE, Excludes};
use tm_index::{IndexTx, Param};

use crate::{Code, Error, Result};

/// A setting's type (11.19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// `int`.
    Int,
    /// `bool`.
    Bool,
    /// `str`.
    Str,
    /// `list of str`.
    ListStr,
}

/// How a value is validated (11.19's Validation column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// None.
    None,
    /// An integer from `lo` to `hi` inclusive.
    Range(i64, i64),
    /// An integer of at least `lo`.
    AtLeast(i64),
    /// An integer of at least `lo`, or unset (`keep.budget_mib`).
    AtLeastOrUnset(i64),
    /// An absolute path.
    AbsolutePath,
    /// Each entry parses as an exclude glob (item 28).
    Globs,
    /// A regular expression (gate C's `login_node.pattern`): accepted as a
    /// non-empty string in gate A, where nothing reads it and the
    /// workspace has no regex crate (D24); the reader validates it.
    Regex,
    /// Paths inside the repository (gate B's `files.agent_denied`): the
    /// 11.7 input-path form, checked by Files' rule in gate A.
    RepoPaths,
}

/// One 11.19 row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Def {
    /// The key.
    pub key: &'static str,
    /// The type.
    pub ty: Type,
    /// The default: an integer, `true`/`false`, a string, or a list, as
    /// 11.19 gives it; `None` for unset.
    pub default: Option<&'static str>,
    /// The validation.
    pub check: Check,
    /// The gate (`'A'` to `'D'`).
    pub gate: char,
}

/// The 11.19 table, in its order.
pub const DEFS: &[Def] = &[
    Def {
        key: "hashing.inline_threshold",
        ty: Type::Int,
        default: Some("64"),
        check: Check::Range(1, 65536),
        gate: 'A',
    },
    Def {
        key: "hashing.threads",
        ty: Type::Int,
        default: Some("1"),
        check: Check::Range(1, 256),
        gate: 'A',
    },
    Def {
        key: "hashing.bandwidth_mib",
        ty: Type::Int,
        default: Some("0"),
        check: Check::AtLeast(0),
        gate: 'A',
    },
    Def {
        key: "hashing.trust_ctime",
        ty: Type::Bool,
        default: Some("true"),
        check: Check::None,
        gate: 'A',
    },
    Def {
        key: "lock.heartbeat_seconds",
        ty: Type::Int,
        default: Some("5"),
        check: Check::Range(1, 60),
        gate: 'A',
    },
    Def {
        key: "lock.takeover_seconds",
        ty: Type::Int,
        default: Some("300"),
        check: Check::Range(30, 86400),
        gate: 'A',
    },
    Def {
        key: "keep.warn_mib",
        ty: Type::Int,
        default: Some("1024"),
        check: Check::AtLeast(1),
        gate: 'A',
    },
    Def {
        key: "keep.budget_mib",
        ty: Type::Int,
        default: None,
        check: Check::AtLeastOrUnset(1),
        gate: 'A',
    },
    Def {
        key: "checker.memory_limit_mib",
        ty: Type::Int,
        default: Some("2048"),
        check: Check::AtLeast(256),
        gate: 'A',
    },
    Def {
        key: "checker.temp_directory",
        ty: Type::Str,
        default: None,
        check: Check::AbsolutePath,
        gate: 'A',
    },
    Def {
        key: "checker.call_seconds",
        ty: Type::Int,
        default: Some("30"),
        check: Check::AtLeast(1),
        gate: 'A',
    },
    Def {
        key: "view.rows_per_page",
        ty: Type::Int,
        default: Some("500"),
        check: Check::AtLeast(1),
        gate: 'A',
    },
    Def {
        key: "manifest.ignore",
        ty: Type::ListStr,
        default: None,
        check: Check::Globs,
        gate: 'A',
    },
    Def {
        key: "login_node.pattern",
        ty: Type::Str,
        default: None,
        check: Check::Regex,
        gate: 'C',
    },
    Def {
        key: "approval.require_all",
        ty: Type::Bool,
        default: Some("false"),
        check: Check::None,
        gate: 'C',
    },
    Def {
        key: "run.late_output_wait",
        ty: Type::Int,
        default: Some("600"),
        check: Check::AtLeast(0),
        gate: 'C',
    },
    Def {
        key: "run.finish_login_limit_mib",
        ty: Type::Int,
        default: Some("1024"),
        check: Check::AtLeast(1),
        gate: 'C',
    },
    Def {
        key: "session.abandon_hours",
        ty: Type::Int,
        default: Some("72"),
        check: Check::AtLeast(1),
        gate: 'B',
    },
    Def {
        key: "session.rows_per_call",
        ty: Type::Int,
        default: Some("10000"),
        check: Check::AtLeast(1),
        gate: 'B',
    },
    Def {
        key: "session.bytes_per_call_mib",
        ty: Type::Int,
        default: Some("64"),
        check: Check::AtLeast(1),
        gate: 'B',
    },
    Def {
        key: "session.calls",
        ty: Type::Int,
        default: Some("5000"),
        check: Check::AtLeast(1),
        gate: 'B',
    },
    Def {
        key: "session.receipt_grace",
        ty: Type::Int,
        default: None,
        check: Check::AtLeast(0),
        gate: 'C',
    },
    Def {
        key: "harness.env_vars",
        ty: Type::ListStr,
        default: None,
        check: Check::None,
        gate: 'A',
    },
    Def {
        key: "files.agent_denied",
        ty: Type::ListStr,
        default: None,
        check: Check::RepoPaths,
        gate: 'B',
    },
];

/// The default `harness.env_vars` (OQ7).
pub const DEFAULT_HARNESS_ENV_VARS: &[&str] = &["AGENTBOX_SESSION", "CLAUDECODE"];

/// The row for a key.
///
/// # Errors
/// `E7001` for an unknown key.
pub fn def(key: &str) -> Result<&'static Def> {
    DEFS.iter()
        .find(|d| d.key == key)
        .ok_or_else(|| Error::code(Code::E7001, format!("unknown setting {key:?}")))
}

fn e7002(key: &str, why: impl std::fmt::Display) -> Error {
    Error::code(Code::E7002, format!("{key}: {why}"))
}

/// Parse the command line's `VALUE...` for `key` into its typed value
/// (list-valued keys take repeated values and replace the whole list).
///
/// # Errors
/// `E7001` for an unknown key; `E7002` for a value that does not parse or
/// fails the row's validation.
pub fn parse_value(key: &str, values: &[String]) -> Result<TypedValue> {
    let d = def(key)?;
    let one = || -> Result<&String> {
        match values {
            [v] => Ok(v),
            _ => Err(e7002(
                key,
                format!("takes one value, {} given", values.len()),
            )),
        }
    };
    let tv = match d.ty {
        Type::Int => {
            let text = one()?;
            let n: i64 = text
                .parse()
                .map_err(|_| e7002(key, format!("{text:?} is not an integer")))?;
            TypedValue::Int(n.into())
        }
        Type::Bool => match one()?.as_str() {
            "true" => TypedValue::Bool(true),
            "false" => TypedValue::Bool(false),
            other => return Err(e7002(key, format!("{other:?} is not `true` or `false`"))),
        },
        Type::Str => TypedValue::str_nfc(one()?),
        Type::ListStr => {
            if values.is_empty() {
                return Err(e7002(key, "a list takes at least one value"));
            }
            TypedValue::List(values.iter().map(|v| TypedValue::str_nfc(v)).collect())
        }
    };
    validate(d, &tv)?;
    Ok(tv)
}

/// Check a typed value against its row (what `settings.set` enforces).
///
/// # Errors
/// `E7002`.
pub fn validate(d: &Def, v: &TypedValue) -> Result<()> {
    let key = d.key;
    let int = |v: &TypedValue| -> Result<i64> {
        match v {
            TypedValue::Int(n) => {
                i64::try_from(n.clone()).map_err(|_| e7002(key, "out of the integer range"))
            }
            _ => Err(e7002(key, "an integer is required")),
        }
    };
    match d.check {
        Check::None => match (d.ty, v) {
            (Type::Bool, TypedValue::Bool(_))
            | (Type::Str, TypedValue::Str(_))
            | (Type::Int, TypedValue::Int(_)) => Ok(()),
            (Type::ListStr, TypedValue::List(items)) => items
                .iter()
                .all(|i| matches!(i, TypedValue::Str(_)))
                .then_some(())
                .ok_or_else(|| e7002(key, "a list of strings is required")),
            _ => Err(e7002(key, "wrong type")),
        },
        Check::Range(lo, hi) => {
            let n = int(v)?;
            (lo..=hi)
                .contains(&n)
                .then_some(())
                .ok_or_else(|| e7002(key, format!("{n} is not between {lo} and {hi}")))
        }
        Check::AtLeast(lo) | Check::AtLeastOrUnset(lo) => {
            let n = int(v)?;
            (n >= lo)
                .then_some(())
                .ok_or_else(|| e7002(key, format!("{n} is below {lo}")))
        }
        Check::AbsolutePath => match v {
            TypedValue::Str(s) if s.starts_with('/') => Ok(()),
            TypedValue::Str(s) => Err(e7002(key, format!("{s:?} is not an absolute path"))),
            _ => Err(e7002(key, "a path is required")),
        },
        Check::Regex => match v {
            TypedValue::Str(s) if !s.is_empty() => Ok(()),
            _ => Err(e7002(key, "a non-empty pattern is required")),
        },
        Check::Globs => {
            let items = strings(v).ok_or_else(|| e7002(key, "a list of globs is required"))?;
            Excludes::parse(&items).map_err(|e| e7002(key, e))?;
            Ok(())
        }
        Check::RepoPaths => {
            let items = strings(v).ok_or_else(|| e7002(key, "a list of paths is required"))?;
            for p in &items {
                tm_files::identity::check_input_path(p).map_err(|e| e7002(key, e))?;
            }
            Ok(())
        }
    }
}

fn strings(v: &TypedValue) -> Option<Vec<String>> {
    match v {
        TypedValue::List(items) => items
            .iter()
            .map(|i| match i {
                TypedValue::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// The resolved settings: every set key's typed value and the event that
/// set it, from the index (`settings` table), with 11.19's defaults for
/// the rest. A key `settings.unset` cleared is not here: 11.17 keeps its
/// row with a `NULL` value beside the unset event, and 11.19 says such a
/// key reads, for every reader, exactly as one never set.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    values: Vec<(String, TypedValue, Option<String>)>,
}

impl Settings {
    /// Read the `settings` table: the rows that hold a value. A row whose
    /// value is `NULL` (after an unset) or does not read as a typed value
    /// is an unset key.
    ///
    /// # Errors
    /// `Error::Index`.
    pub fn load(tx: &mut IndexTx<'_>) -> Result<Settings> {
        let rows = tx.query_rows("SELECT key, value, event_id FROM settings", &[])?;
        let mut values = Vec::new();
        for r in rows {
            let key = r.text(0).unwrap_or_default().to_owned();
            let Some(text) = r.text(1) else {
                continue;
            };
            let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
            let Ok(value) = TypedValue::from_json(&v, "") else {
                continue;
            };
            values.push((key, value, r.text(2).map(str::to_owned)));
        }
        Ok(Settings { values })
    }

    /// Settings with every default (no record read).
    #[must_use]
    pub fn defaults() -> Settings {
        Settings::default()
    }

    /// The current value of `key`: the set value, else the 11.19 default,
    /// else `None` (unset).
    #[must_use]
    pub fn get(&self, key: &str) -> Option<TypedValue> {
        if let Some((_, v, _)) = self.values.iter().find(|(k, _, _)| k == key) {
            return Some(v.clone());
        }
        let d = DEFS.iter().find(|d| d.key == key)?;
        default_value(d)
    }

    /// The event that set `key`, if one did.
    #[must_use]
    pub fn set_by(&self, key: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(k, _, _)| k == key)
            .and_then(|(_, _, e)| e.as_deref())
    }

    /// An integer setting (its default when unset).
    #[must_use]
    pub fn int(&self, key: &str) -> Option<i64> {
        match self.get(key)? {
            TypedValue::Int(n) => i64::try_from(n).ok(),
            _ => None,
        }
    }

    /// An integer setting as `u64`. [`Settings::get`] supplies the 11.19
    /// default, so a key with a default always reads a value here and no
    /// reader keeps a second copy of the table's numbers (review n6); a key
    /// with no default reads 0 when unset (`keep.budget_mib` is read
    /// through [`Settings::int`], which keeps the `None`).
    #[must_use]
    pub fn u64_of(&self, key: &str) -> u64 {
        self.int(key)
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(0)
    }

    /// A boolean setting through [`Settings::get`]; `false` when unset
    /// with no default.
    #[must_use]
    pub fn bool_of(&self, key: &str) -> bool {
        matches!(self.get(key), Some(TypedValue::Bool(true)))
    }

    /// A string setting.
    #[must_use]
    pub fn str(&self, key: &str) -> Option<String> {
        match self.get(key)? {
            TypedValue::Str(s) => Some(s),
            _ => None,
        }
    }

    /// A list setting's strings.
    #[must_use]
    pub fn list(&self, key: &str) -> Option<Vec<String>> {
        self.get(key).as_ref().and_then(strings)
    }

    /// `manifest.ignore`, the default list when unset (5.5).
    #[must_use]
    pub fn manifest_ignore(&self) -> Vec<String> {
        self.list("manifest.ignore")
            .unwrap_or_else(|| DEFAULT_IGNORE.iter().map(|s| (*s).to_owned()).collect())
    }

    /// The harness variables detected (11.19; OQ7; 5.5): the built-in
    /// list, which always applies, followed by the names
    /// `harness.env_vars` adds. No value of the setting removes a built-in
    /// name, and an unset leaves the built-in list alone.
    #[must_use]
    pub fn harness_env_vars(&self) -> Vec<String> {
        let mut names: Vec<String> = DEFAULT_HARNESS_ENV_VARS
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        for extra in self.list("harness.env_vars").unwrap_or_default() {
            if !names.contains(&extra) {
                names.push(extra);
            }
        }
        names
    }

    /// The hashing settings (item 27).
    #[must_use]
    pub fn hash_settings(&self) -> tm_fsfacts::hash::HashSettings {
        tm_fsfacts::hash::HashSettings {
            threads: usize::try_from(self.u64_of("hashing.threads")).unwrap_or(usize::MAX),
            bandwidth_mib: self.u64_of("hashing.bandwidth_mib"),
        }
    }

    /// The re-hash settings (item 30).
    #[must_use]
    pub fn rehash_settings(&self) -> tm_fsfacts::needs_rehash::RehashSettings {
        tm_fsfacts::needs_rehash::RehashSettings {
            inline_threshold_mib: self.u64_of("hashing.inline_threshold"),
            trust_ctime: self.bool_of("hashing.trust_ctime"),
        }
    }

    /// The lock options (3.1; OQ2).
    #[must_use]
    pub fn lock_options(&self) -> tm_record::LockOptions {
        tm_record::LockOptions {
            heartbeat: std::time::Duration::from_secs(self.u64_of("lock.heartbeat_seconds")),
            takeover: std::time::Duration::from_secs(self.u64_of("lock.takeover_seconds")),
            ..tm_record::LockOptions::default()
        }
    }

    /// The engine settings (11.19; `checker.temp_directory` defaults to
    /// the parse cache directory the caller names, item 76).
    #[must_use]
    pub fn engine_settings(&self, parse_cache_dir: &std::path::Path) -> tm_duckdb::EngineSettings {
        tm_duckdb::EngineSettings {
            memory_limit_mib: self.u64_of("checker.memory_limit_mib"),
            temp_directory: self
                .str("checker.temp_directory")
                .unwrap_or_else(|| parse_cache_dir.to_string_lossy().into_owned()),
            call_seconds: self.u64_of("checker.call_seconds"),
        }
    }

    /// `view.rows_per_page`.
    #[must_use]
    pub fn rows_per_page(&self) -> usize {
        usize::try_from(self.u64_of("view.rows_per_page")).unwrap_or(usize::MAX)
    }

    /// `settings.show`: every key with its value, default, and the event
    /// that set it (section 10).
    #[must_use]
    pub fn show(&self) -> Value {
        Value::Array(
            DEFS.iter()
                .map(|d| {
                    json!({
                        "key": d.key,
                        "value": self.get(d.key).map_or(Value::Null, |v| v.to_json()),
                        "default": default_value(d).map_or(Value::Null, |v| v.to_json()),
                        "set_by": self.set_by(d.key),
                        "gate": d.gate.to_string(),
                    })
                })
                .collect(),
        )
    }
}

/// The 11.19 default of a row as a typed value, `None` for unset.
#[must_use]
pub fn default_value(d: &Def) -> Option<TypedValue> {
    match d.key {
        "manifest.ignore" => Some(TypedValue::List(
            DEFAULT_IGNORE
                .iter()
                .map(|s| TypedValue::str_nfc(s))
                .collect(),
        )),
        "harness.env_vars" => Some(TypedValue::List(
            DEFAULT_HARNESS_ENV_VARS
                .iter()
                .map(|s| TypedValue::str_nfc(s))
                .collect(),
        )),
        _ => {
            let text = d.default?;
            Some(match d.ty {
                Type::Int => TypedValue::Int(text.parse::<i64>().unwrap_or(0).into()),
                Type::Bool => TypedValue::Bool(text == "true"),
                Type::Str | Type::ListStr => TypedValue::str_nfc(text),
            })
        }
    }
}

/// The `settings` row for the fold: canonical JSON of the value, `NULL`
/// for an unset.
pub(crate) fn fold_settings_changed(
    tx: &mut IndexTx<'_>,
    event_id: &str,
    body: &serde_json::Map<String, Value>,
) -> Result<()> {
    let key = body.get("key").and_then(Value::as_str).unwrap_or_default();
    let value = match body.get("value") {
        None | Some(Value::Null) => None,
        Some(v) => Some(tm_formats::canonical::canonical(v)?),
    };
    tx.execute(
        "INSERT OR REPLACE INTO settings (key, value, event_id) VALUES (?, ?, ?)",
        &[Param::from(key), Param::from(value), Param::from(event_id)],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_validates() {
        let v = parse_value("hashing.threads", &["4".into()]).unwrap();
        assert_eq!(v, TypedValue::Int(4.into()));
        assert_eq!(
            parse_value("hashing.threads", &["0".into()])
                .unwrap_err()
                .catalog_code(),
            Some(Code::E7002)
        );
        assert_eq!(
            parse_value("nope", &["1".into()])
                .unwrap_err()
                .catalog_code(),
            Some(Code::E7001)
        );
        assert_eq!(
            parse_value("hashing.trust_ctime", &["no".into()])
                .unwrap_err()
                .catalog_code(),
            Some(Code::E7002)
        );
        let globs =
            parse_value("manifest.ignore", &["*.swp".into(), ".snakemake/".into()]).unwrap();
        assert!(matches!(globs, TypedValue::List(ref l) if l.len() == 2));
        assert_eq!(
            parse_value("manifest.ignore", &["a/b/".into()])
                .unwrap_err()
                .catalog_code(),
            Some(Code::E7002)
        );
        assert_eq!(
            parse_value("checker.temp_directory", &["rel/path".into()])
                .unwrap_err()
                .catalog_code(),
            Some(Code::E7002)
        );
        assert_eq!(
            parse_value("files.agent_denied", &["../x".into()])
                .unwrap_err()
                .catalog_code(),
            Some(Code::E7002)
        );
        let s = Settings::defaults();
        assert_eq!(s.int("view.rows_per_page"), Some(500));
        // Review n6: the typed readers hold no numbers of their own; each
        // reads 11.19's default through `get`.
        let default_of = |k: &str| -> u64 {
            match default_value(def(k).unwrap()).unwrap() {
                TypedValue::Int(n) => u64::try_from(n).unwrap(),
                other => panic!("{k} has a non-integer default {other:?}"),
            }
        };
        let as_u64 = |n: usize| u64::try_from(n).unwrap();
        let checks = [
            ("view.rows_per_page", as_u64(s.rows_per_page())),
            ("hashing.threads", as_u64(s.hash_settings().threads)),
            ("hashing.bandwidth_mib", s.hash_settings().bandwidth_mib),
            (
                "hashing.inline_threshold",
                s.rehash_settings().inline_threshold_mib,
            ),
            (
                "lock.heartbeat_seconds",
                s.lock_options().heartbeat.as_secs(),
            ),
            ("lock.takeover_seconds", s.lock_options().takeover.as_secs()),
            (
                "checker.memory_limit_mib",
                s.engine_settings(std::path::Path::new("/tmp"))
                    .memory_limit_mib,
            ),
            (
                "checker.call_seconds",
                s.engine_settings(std::path::Path::new("/tmp")).call_seconds,
            ),
            ("keep.warn_mib", s.u64_of("keep.warn_mib")),
        ];
        for (key, read) in checks {
            assert_eq!(
                read,
                default_of(key),
                "looked for {key}'s reader to give the DEFS default; got {read}"
            );
        }
        assert!(
            s.rehash_settings().trust_ctime,
            "looked for hashing.trust_ctime's default, true"
        );
        // `keep.budget_mib` has no default: the table says so, `get` and
        // `int` read nothing, and only `u64_of` substitutes 0.
        assert_eq!(
            default_value(def("keep.budget_mib").unwrap()),
            None,
            "keep.budget_mib's DEFS entry carries no default"
        );
        assert_eq!(s.get("keep.budget_mib"), None);
        assert_eq!(s.int("keep.budget_mib"), None);
        assert_eq!(s.u64_of("keep.budget_mib"), 0, "no default: 0 when unset");
        assert_eq!(s.harness_env_vars(), vec!["AGENTBOX_SESSION", "CLAUDECODE"]);
        assert_eq!(s.manifest_ignore().len(), DEFAULT_IGNORE.len());
        assert_eq!(s.show().as_array().unwrap().len(), DEFS.len());
    }

    /// 11.19 (owner ruling, 2026-12-03): a set key reads its value with the
    /// event that set it; after an unset the key reads as never set, the
    /// default with no event, for `get`, the typed readers, and `show`
    /// alike. `load` reads the rows as 11.17 leaves them: a set key's value
    /// beside its event, and after an unset a `NULL` value beside the unset
    /// event.
    #[test]
    fn a_set_key_reads_its_value_and_an_unset_one_reads_as_never_set() {
        let mut fx = crate::testutil::Fixture::init();
        let row_of = |s: &Settings| {
            s.show()
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["key"] == "view.rows_per_page")
                .cloned()
                .unwrap()
        };
        let mut load_after = |sql: &str| -> Settings {
            let mut tx = fx.core.tx().unwrap();
            tx.execute(sql, &[]).unwrap();
            let s = Settings::load(&mut tx).unwrap();
            tx.commit().unwrap();
            s
        };
        let set = load_after(
            "INSERT OR REPLACE INTO settings (key, value, event_id) \
             VALUES ('view.rows_per_page', '{\"t\":\"int\",\"v\":\"3\"}', 'sha256:set')",
        );
        assert_eq!(
            set.get("view.rows_per_page"),
            Some(TypedValue::Int(3.into()))
        );
        assert_eq!(set.rows_per_page(), 3);
        assert_eq!(set.set_by("view.rows_per_page"), Some("sha256:set"));
        assert_eq!(row_of(&set)["value"], json!({"t": "int", "v": "3"}));
        assert_eq!(row_of(&set)["set_by"], "sha256:set");
        let unset = load_after(
            "INSERT OR REPLACE INTO settings (key, value, event_id) \
             VALUES ('view.rows_per_page', NULL, 'sha256:unset')",
        );
        assert_eq!(
            unset.get("view.rows_per_page"),
            Some(TypedValue::Int(500.into())),
            "after an unset the effective value is the 11.19 default"
        );
        assert_eq!(
            unset.rows_per_page(),
            500,
            "the reader behind every page cap"
        );
        assert_eq!(
            unset.set_by("view.rows_per_page"),
            None,
            "the unset event is not a set_by"
        );
        assert_eq!(row_of(&unset)["value"], json!({"t": "int", "v": "500"}));
        assert_eq!(row_of(&unset)["set_by"], Value::Null);
        assert_eq!(unset.get("keep.budget_mib"), None, "no default: unset");
    }

    /// 11.19 (owner ruling on re-audit r2, 2026-12-09): `harness.env_vars`
    /// adds names to the built-in list; a stored list without the built-in
    /// names still leaves them detected, and an unset leaves the built-in
    /// list alone.
    #[test]
    fn harness_env_vars_adds_to_the_built_in_list_and_removes_none() {
        let mut fx = crate::testutil::Fixture::init();
        let stored = TypedValue::List(vec![
            TypedValue::str_nfc("TM_EXTRA_HARNESS"),
            TypedValue::str_nfc("CLAUDECODE"),
        ])
        .to_json();
        let mut load_after = |sql: &str, params: &[tm_index::Param]| -> Settings {
            let mut tx = fx.core.tx().unwrap();
            tx.execute(sql, params).unwrap();
            let s = Settings::load(&mut tx).unwrap();
            tx.commit().unwrap();
            s
        };
        let set = load_after(
            "INSERT OR REPLACE INTO settings (key, value, event_id) \
             VALUES ('harness.env_vars', ?, 'sha256:set')",
            &[tm_index::Param::from(stored.to_string().as_str())],
        );
        assert_eq!(
            set.list("harness.env_vars"),
            Some(vec!["TM_EXTRA_HARNESS".to_owned(), "CLAUDECODE".to_owned()]),
            "looked for the stored list as set"
        );
        let detected = set.harness_env_vars();
        assert_eq!(
            detected,
            vec!["AGENTBOX_SESSION", "CLAUDECODE", "TM_EXTRA_HARNESS"],
            "looked for the built-in names first, then the added name, each once; got {detected:?}"
        );
        let unset = load_after(
            "INSERT OR REPLACE INTO settings (key, value, event_id) \
             VALUES ('harness.env_vars', NULL, 'sha256:unset')",
            &[],
        );
        let detected = unset.harness_env_vars();
        assert_eq!(
            detected, DEFAULT_HARNESS_ENV_VARS,
            "looked for the built-in list alone after an unset; got {detected:?}"
        );
    }
}
