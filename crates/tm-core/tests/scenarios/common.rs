//! The fixture project every scenario shares (item 82a): a copy of the
//! workspace `fixtures/` under a temporary directory, initialized with
//! `tm init`, the five files registered in order (`F1` to `F5`), the three
//! parse specs set from `specs/*.json`, the panels on `F5`, `report.md`
//! registered as `T1`, and the ten claims added from `claims/<n>/args.txt`.

use std::path::{Path, PathBuf};

use serde_json::Value;
use tm_core::api::{ClaimRef, Kind, Registration};
use tm_core::ops::{claim_add, file_panels, file_register, project_init, report_add, table_spec};
use tm_core::{Core, Dirs, OwnerCap};

pub const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

/// One project: the repository, the open Core, and the capability.
pub struct Fx {
    /// The open project; declared first so it is dropped before the
    /// directory it lives in (fields drop in declaration order).
    pub core: Core,
    /// The owner's capability.
    pub cap: OwnerCap,
    /// The repository root (a copy of `fixtures/` with `.git`).
    pub repo: PathBuf,
    /// Holds every directory; dropped last.
    pub tmp: tempfile::TempDir,
}

pub fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// A short excerpt of a text for a failure message.
pub fn excerpt(text: &str) -> String {
    let t: String = text.chars().take(240).collect();
    if t.len() < text.len() {
        format!("{t}...")
    } else {
        t
    }
}

/// `page` holds `needle`.
pub fn has(page: &str, needle: &str, why: &str) {
    assert!(
        page.contains(needle),
        "{why}: looked for {needle:?}; {}",
        match page.find(needle) {
            Some(_) => String::new(),
            None => format!("(absent) page opens: {}", excerpt(page)),
        }
    );
}

impl Fx {
    /// `tm init --record <tmp>/record` on a copy of the fixture.
    pub fn init() -> Fx {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        copy_tree(Path::new(FIXTURES), &repo);
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let record = tmp.path().join("record");
        let cap = OwnerCap::for_tests();
        let (core, _) = project_init::init(
            &cap,
            &repo,
            &record,
            Dirs::under(tmp.path()),
            None,
            |_, _| {},
        )
        .expect("tm init");
        Fx {
            core,
            cap,
            repo,
            tmp,
        }
    }

    /// The five registrations, the three specs, the panels, and the report.
    pub fn registered() -> Fx {
        let mut fx = Fx::init();
        let files = [
            (
                "de.tsv",
                "Differential expression, cold stress",
                "Per-gene log2 fold change, adjusted p-value, and base mean",
            ),
            (
                "samples.tsv",
                "Sample sheet",
                "Six samples, two conditions, three batches",
            ),
            (
                "counts.tsv",
                "Raw counts",
                "Integer counts per gene and sample",
            ),
            ("figure.pdf", "Figure 1", "Two pages of plots"),
            ("figure.png", "Figure 1 panels", "Panels A and B"),
        ];
        for (path, title, description) in files {
            file_register::register(
                &mut fx.core,
                &fx.cap,
                &file_register::Args {
                    path: Path::new(path),
                    registration: Registration {
                        title: title.into(),
                        description: description.into(),
                        source: Some("fixture".into()),
                    },
                    checksums: None,
                    defer_hash: false,
                },
            )
            .unwrap_or_else(|e| panic!("register {path}: {e}"));
        }
        for (handle, spec) in [("F1", "de"), ("F2", "samples"), ("F3", "counts")] {
            let draft: Value = serde_json::from_str(
                &std::fs::read_to_string(fx.repo.join(format!("specs/{spec}.json"))).unwrap(),
            )
            .unwrap();
            table_spec::set(&mut fx.core, &fx.cap, handle, &draft)
                .unwrap_or_else(|e| panic!("table spec {handle}: {e}"));
        }
        file_panels::set(&mut fx.core, &fx.cap, "F5", &["A".into(), "B".into()]).unwrap();
        report_add::add(&mut fx.core, &fx.cap, Path::new("report.md")).unwrap();
        fx
    }

    /// The fixture with its ten claims added. Each add keeps the versions
    /// it cites (7.1: an owner claim's add is its first promotion), so
    /// after this every version the ten claims cite, `F1@v1` to `F5@v1`,
    /// is kept.
    pub fn with_claims() -> Fx {
        Fx::with_claims_after(|_| {})
    }

    /// [`Fx::with_claims`] with `setup` run between the registrations and
    /// the ten adds: where a scenario needs a cited version without kept
    /// bytes, the owner keeps its fingerprint only here, the one choice
    /// an add does not override (5.6).
    pub fn with_claims_after(setup: impl FnOnce(&mut Fx)) -> Fx {
        let mut fx = Fx::registered();
        setup(&mut fx);
        for n in 1..=10 {
            let args = fx.claim_args(n);
            claim_add::add(&mut fx.core, &fx.cap, &args)
                .unwrap_or_else(|e| panic!("claim {n}: {e}"))
                .into_added()
                .unwrap_or_else(|| panic!("claim {n}: a keep asked for confirmation"));
        }
        fx
    }

    /// `claims/<n>/args.txt` as `claim.add`'s arguments.
    pub fn claim_args(&self, n: u32) -> claim_add::Args {
        let dir = self.repo.join(format!("claims/{n}"));
        let text = std::fs::read_to_string(dir.join("args.txt")).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut args = claim_add::Args {
            report: String::new(),
            expected_ref: None,
            sentence: String::new(),
            cited: Vec::new(),
            steps_file: None,
            assert_file: None,
            kind: Kind::Qualitative,
            qualifiers: None,
            keep_confirmed: false,
        };
        let mut i = 0;
        while i + 1 < lines.len() {
            let (flag, value) = (lines[i], lines[i + 1]);
            match flag {
                "--report" => args.report = value.to_owned(),
                "--ref" => args.expected_ref = Some(ClaimRef::parse(value).unwrap()),
                "--sentence" => args.sentence = value.to_owned(),
                "--cited" => args.cited.push(value.to_owned()),
                "--steps" => args.steps_file = Some(dir.join(value)),
                "--assert" => args.assert_file = Some(dir.join(value)),
                "--kind" => args.kind = Kind::parse(value).unwrap(),
                "--qualifiers" => args.qualifiers = Some(value.to_owned()),
                other => panic!("claims/{n}/args.txt: unknown argument {other}"),
            }
            i += 2;
        }
        args
    }

    /// The fixture's `expected.json`.
    pub fn expected(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.repo.join("expected.json")).unwrap())
            .unwrap()
    }

    /// The `tm-data` block of a written page.
    pub fn tm_data(html: &str) -> Vec<Value> {
        let marker = "id=\"tm-data\">";
        let start = html.find(marker).unwrap() + marker.len();
        let end = start + html[start..].find("</script>").unwrap();
        serde_json::from_str(&html[start..end]).unwrap()
    }

    /// Export the static view into `<tmp>/<name>`.
    pub fn export(&mut self, name: &str) -> PathBuf {
        let out = self.tmp.path().join(name);
        tm_core::ops::view_export::export(&mut self.core, &self.cap, &out).expect("tm view --out");
        out
    }
}

/// The verdict of a `claims.list` entry as `{"evidence","assertion"}`.
pub fn outcomes(entry: &Value) -> Value {
    serde_json::json!({
        "evidence": entry["verdict"]["evidence"],
        "assertion": entry["verdict"]["assertion"],
    })
}
