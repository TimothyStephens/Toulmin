//! Item 31: temp-dir cases for snapshots, the racy rule, the re-hash
//! decision, exclusions, and manifest diffs.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test harness: panics report setup failures"
)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime};

use tm_fsfacts::hash::{HashSettings, hash_file};
use tm_fsfacts::manifest::{DEFAULT_IGNORE, Manifest};
use tm_fsfacts::needs_rehash::{Context, Decision, RehashSettings, decide};
use tm_fsfacts::racy::{Marker, is_racy};
use tm_fsfacts::snapshot::Snapshot;
use tm_fsfacts::time::Time;

fn write(path: &Path, bytes: &[u8]) {
    let mut f = fs::File::create(path).unwrap();
    f.write_all(bytes).unwrap();
    f.sync_all().unwrap();
}

fn is_later(a: Time, b: Time) -> bool {
    (a.secs, a.nanos) > (b.secs, b.nanos)
}

/// Wait until the filesystem stamps a new write later than `after`'s
/// times, whatever its timestamp granularity: the next change then gets
/// a later mtime and ctime.
fn tick_past(dir: &Path, after: &Snapshot) {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let probe = dir.join(".tick");
    loop {
        write(&probe, b"t");
        let now = Snapshot::take(&probe).unwrap();
        fs::remove_file(&probe).unwrap();
        if is_later(now.mtime, after.mtime) && is_later(now.ctime, after.ctime) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the filesystem clock did not move past {after:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn decide_run(prev: &Snapshot, cur: &Snapshot) -> Decision {
    decide(
        Some(prev),
        cur,
        false,
        &RehashSettings::default(),
        Context::Run,
    )
}

#[test]
fn unchanged_and_size_change() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.txt");
    write(&p, b"hello");
    let s1 = Snapshot::take(&p).unwrap();
    let s2 = Snapshot::take(&p).unwrap();
    assert_eq!(s1, s2);
    assert_eq!(decide_run(&s1, &s2), Decision::Unchanged);
    write(&p, b"hello, world");
    let s3 = Snapshot::take(&p).unwrap();
    assert_ne!(s1.size, s3.size);
    assert_eq!(decide_run(&s1, &s3), Decision::HashNow);
}

#[test]
fn mtime_unchanged_content_change_is_caught_by_ctime() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.txt");
    write(&p, b"hello");
    let s1 = Snapshot::take(&p).unwrap();
    let old_mtime = fs::metadata(&p).unwrap().modified().unwrap();
    tick_past(dir.path(), &s1);
    write(&p, b"jello");
    fs::File::options()
        .write(true)
        .open(&p)
        .unwrap()
        .set_modified(old_mtime)
        .unwrap();
    let s2 = Snapshot::take(&p).unwrap();
    assert_eq!(s1.size, s2.size);
    assert_eq!(s1.mtime, s2.mtime, "mtime was restored");
    assert_ne!(s1.ctime, s2.ctime, "ctime moved");
    assert_eq!(decide_run(&s1, &s2), Decision::HashNow);
    let untrusting = RehashSettings {
        trust_ctime: false,
        ..RehashSettings::default()
    };
    assert_eq!(
        decide(Some(&s1), &s2, false, &untrusting, Context::Run),
        Decision::Unchanged
    );
}

#[test]
fn mtime_equal_to_marker_is_rehashed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.txt");
    write(&p, b"hello");
    let marker = Marker::touch(dir.path()).unwrap();
    let marker_time = SystemTime::UNIX_EPOCH
        + Duration::new(
            u64::try_from(marker.mtime.secs).unwrap(),
            marker.mtime.nanos,
        );
    fs::File::options()
        .write(true)
        .open(&p)
        .unwrap()
        .set_modified(marker_time)
        .unwrap();
    let s = Snapshot::take(&p).unwrap();
    assert_eq!(s.mtime, marker.mtime);
    assert!(is_racy(&s, &marker));
    assert_eq!(
        decide(
            Some(&s),
            &s,
            is_racy(&s, &marker),
            &RehashSettings::default(),
            Context::Run
        ),
        Decision::HashNow
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let later = loop {
        let m = Marker::touch(dir.path()).unwrap();
        if is_later(m.mtime, s.mtime) {
            break m;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the clock did not move"
        );
        std::thread::sleep(Duration::from_millis(1));
    };
    assert!(!is_racy(&s, &later));
    assert_eq!(
        decide(
            Some(&s),
            &s,
            is_racy(&s, &later),
            &RehashSettings::default(),
            Context::Run
        ),
        Decision::Unchanged
    );
}

#[test]
fn excluded_entries_and_manifest_diff() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("sub/.snakemake/x")).unwrap();
    fs::create_dir_all(root.join("sub/deeper")).unwrap();
    write(&root.join("b.csv"), b"1,2\n");
    write(&root.join("a.csv"), b"3,4\n");
    write(&root.join("sub/deeper/c.txt"), b"c");
    write(&root.join("sub/.snakemake/x/log"), b"log");
    write(&root.join("sub/notes.swp"), b"swap");
    write(&root.join(".DS_Store"), b"mac");
    std::os::unix::fs::symlink(root.join("a.csv"), root.join("link.csv")).unwrap();
    let ignore: Vec<String> = DEFAULT_IGNORE.iter().map(|s| (*s).to_owned()).collect();
    let settings = HashSettings {
        threads: 2,
        bandwidth_mib: 0,
    };
    let m1 = Manifest::build(root, &ignore, &settings).unwrap();
    let paths: Vec<&str> = m1.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        paths,
        ["a.csv", "b.csv", "link.csv", "sub/deeper/c.txt"],
        "sorted, excluded, the link to a file is an entry"
    );
    assert_eq!(m1.size(), 4 + 4 + 4 + 1);
    assert_eq!(m1.ignore, ignore);
    assert_eq!(
        m1.entries[0].fingerprint,
        hash_file(&root.join("a.csv"), &HashSettings::default())
            .unwrap()
            .fingerprint
    );
    let json = m1.entries_json();
    assert_eq!(json[3]["path"], "sub/deeper/c.txt");
    assert_eq!(json[3]["snapshot"]["size"], 1);

    for name in ["a.csv", "b.csv", "sub/deeper/c.txt"] {
        tick_past(root, &Snapshot::take(&root.join(name)).unwrap());
    }
    write(&root.join("b.csv"), b"1,2,3\n");
    fs::remove_file(root.join("a.csv")).unwrap();
    write(&root.join("sub/d.txt"), b"d");
    let m2 = Manifest::build(root, &ignore, &settings).unwrap();
    let d = m2.diff(&m1);
    assert_eq!(d.added, ["sub/d.txt"]);
    assert_eq!(
        d.removed,
        ["a.csv", "link.csv"],
        "a dangling link is no entry"
    );
    assert_eq!(d.modified, ["b.csv"]);
    assert!(m1.diff(&m1).is_empty());
}

#[test]
fn manifests_differing_only_in_mtime_and_ino_share_a_fingerprint() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    fs::create_dir_all(a.join("sub")).unwrap();
    fs::create_dir_all(b.join("sub")).unwrap();
    for root in [&a, &b] {
        write(&root.join("x.csv"), b"1,2\n");
        write(&root.join("sub/y.txt"), b"why");
    }
    // Different files: different inodes already; push b's mtimes apart too.
    let older = SystemTime::now() - Duration::from_secs(3600);
    for rel in ["x.csv", "sub/y.txt"] {
        fs::File::options()
            .write(true)
            .open(b.join(rel))
            .unwrap()
            .set_modified(older)
            .unwrap();
    }
    let ignore: Vec<String> = Vec::new();
    let settings = HashSettings::default();
    let ma = Manifest::build(&a, &ignore, &settings).unwrap();
    let mb = Manifest::build(&b, &ignore, &settings).unwrap();
    assert_eq!(ma.entries.len(), 2);
    for (ea, eb) in ma.entries.iter().zip(&mb.entries) {
        assert_eq!(ea.path, eb.path);
        assert_eq!(ea.fingerprint, eb.fingerprint);
        assert_ne!(ea.snapshot.ino, eb.snapshot.ino);
        assert_ne!(ea.snapshot.mtime, eb.snapshot.mtime);
    }
    assert_ne!(ma.entries_json(), mb.entries_json(), "snapshots differ");
    assert_eq!(ma.fingerprint().unwrap(), mb.fingerprint().unwrap());
    let json = ma.to_json().unwrap();
    assert_eq!(json["fingerprint"], ma.fingerprint().unwrap().as_str());
    assert_eq!(json["entries"], ma.entries_json());
    assert_eq!(json["ignore"], serde_json::json!([]));

    // One changed byte changes it.
    write(&b.join("sub/y.txt"), b"whz");
    let mb2 = Manifest::build(&b, &ignore, &settings).unwrap();
    assert_ne!(ma.fingerprint().unwrap(), mb2.fingerprint().unwrap());
    // And a renamed entry changes it with the same bytes.
    fs::rename(a.join("x.csv"), a.join("z.csv")).unwrap();
    let ma2 = Manifest::build(&a, &ignore, &settings).unwrap();
    assert_ne!(ma.fingerprint().unwrap(), ma2.fingerprint().unwrap());
}

#[test]
fn links_to_files_are_entries_links_to_directories_and_dangling_links_are_not() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("real")).unwrap();
    write(&root.join("real/data.csv"), b"k,v\n1,2\n");
    write(&root.join("top.txt"), b"top");
    // A link to a regular file, by a relative target.
    std::os::unix::fs::symlink("real/data.csv", root.join("published.csv")).unwrap();
    // A link to a directory, which would be a cycle if walked.
    std::os::unix::fs::symlink(root, root.join("loop")).unwrap();
    std::os::unix::fs::symlink("real", root.join("real_again")).unwrap();
    // A dangling link.
    std::os::unix::fs::symlink("nowhere.txt", root.join("dangling")).unwrap();
    let m = Manifest::build(root, &[], &HashSettings::default()).unwrap();
    let paths: Vec<&str> = m.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["published.csv", "real/data.csv", "top.txt"]);
    let target = &m.entries[1];
    let link = &m.entries[0];
    assert_eq!(
        link.fingerprint, target.fingerprint,
        "the target's fingerprint"
    );
    assert_eq!(link.snapshot, target.snapshot, "the target's snapshot");
    assert_eq!(m.size(), 8 + 8 + 3);
    // A directory of links only has the entries of its targets, not [].
    let pub_dir = root.join("results");
    fs::create_dir_all(&pub_dir).unwrap();
    std::os::unix::fs::symlink(root.join("real/data.csv"), pub_dir.join("out.csv")).unwrap();
    let p = Manifest::build(&pub_dir, &[], &HashSettings::default()).unwrap();
    assert_eq!(p.entries.len(), 1);
    assert_eq!(p.entries[0].path, "out.csv");
    assert_eq!(p.entries[0].fingerprint, target.fingerprint);
}

/// Item 28: a link that resolves to nothing for any reason (a link to
/// itself, a loop of links, a path through a regular file), a FIFO, and a
/// socket are not entries, and none of them stops the walk.
#[test]
fn unresolvable_links_pipes_and_sockets_are_not_entries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("top.txt"), b"top");
    std::os::unix::fs::symlink("self", root.join("self")).unwrap();
    std::os::unix::fs::symlink("loop_b", root.join("loop_a")).unwrap();
    std::os::unix::fs::symlink("loop_a", root.join("loop_b")).unwrap();
    std::os::unix::fs::symlink("top.txt/sub", root.join("through_a_file")).unwrap();
    let status = std::process::Command::new("mkfifo")
        .arg(root.join("pipe"))
        .status()
        .unwrap();
    assert!(status.success(), "mkfifo");
    let _socket = std::os::unix::net::UnixListener::bind(root.join("socket")).unwrap();
    let m = Manifest::build(root, &[], &HashSettings::default()).unwrap();
    let paths: Vec<&str> = m.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["top.txt"]);
}

#[test]
fn non_utf8_entry_is_e3003() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join(std::ffi::OsStr::from_bytes(b"bad\xff.txt"));
    write(&bad, b"x");
    let err = Manifest::build(dir.path(), &[], &HashSettings::default()).unwrap_err();
    match err {
        tm_fsfacts::Error::Format(e) => assert_eq!(e.code, tm_formats::Code::E3003),
        other @ tm_fsfacts::Error::Io { .. } => panic!("{other}"),
    }
}

/// What is not an entry is skipped before its name is read: a socket and
/// a dangling link with non-UTF-8 names do not stop the walk (item 28).
#[test]
fn a_non_entry_with_a_non_utf8_name_is_skipped() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("top.txt"), b"top");
    let name = |b: &[u8]| root.join(std::ffi::OsStr::from_bytes(b));
    let _socket = std::os::unix::net::UnixListener::bind(name(b"sock\xff")).unwrap();
    std::os::unix::fs::symlink("missing", name(b"link\xfe")).unwrap();
    let m = Manifest::build(root, &[], &HashSettings::default()).unwrap();
    let paths: Vec<&str> = m.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["top.txt"]);
}

/// A FIFO at a path to hash is refused before the open, which would block
/// until a writer came (full review of 2026-12-22, "Possible issues": a
/// FIFO at a registered path hangs `tm status` on kernels without statx).
#[test]
fn hashing_a_fifo_is_refused_instead_of_blocking() {
    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("pipe");
    let status = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(status.success(), "mkfifo");
    let err = hash_file(&pipe, &HashSettings::default()).unwrap_err();
    assert!(
        err.to_string().contains("not a regular file"),
        "the refusal names the reason; got {err}"
    );
    let _ = Snapshot::take(&pipe).unwrap();
}

/// Two files whose names are one name in NFC and NFD (`café`) would be one
/// manifest entry twice; the error names both files (full review of
/// 2026-12-22, "Possible issues": NFC/NFD twin names made `tm status` fail
/// with a bare E1002).
#[test]
fn twin_names_under_normalization_are_named_in_the_error() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("caf\u{e9}.txt"), b"nfc");
    write(&dir.path().join("cafe\u{301}.txt"), b"nfd");
    let err = Manifest::build(dir.path(), &[], &HashSettings::default()).unwrap_err();
    let text = err.to_string();
    assert!(
        text.contains("normalize to one name") && text.contains("rename one of them"),
        "{text}"
    );
}
