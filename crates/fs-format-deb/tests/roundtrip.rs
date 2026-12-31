//! Pattern: none (test). The reader returns what the writer was given, and every compression reads.

mod common;

use common::{deb, files, gzip, plain, run, xz, zstd};
use fs_format_deb::{EntryKind, Limits, bytes};
use fs_lib_package_spec::{Link, Obsolete, PackageKind, PackageSpec, Req, ReqKind, SpecFile};
use md5::{Digest, Md5};

fn spec() -> PackageSpec {
    PackageSpec {
        name: "fs-thing".into(),
        arch: "noarch".into(),
        version: "1.2.3".into(),
        release: "1".into(),
        license: "MIT".into(),
        summary: "A thing".into(),
        description: "First line.\n\nSecond line.".into(),
        url: Some("https://example.org/thing".into()),
        files: vec![
            SpecFile::dir("/usr/share/freesynergy/programs/thing", 0o750).unwrap(),
            common::program_file("fs-thing", "1.2.3"),
            SpecFile::file(
                "/usr/share/freesynergy/programs/thing/a.txt",
                b"hello\n".to_vec(),
                0o644,
                false,
            )
            .unwrap(),
            SpecFile::file(
                "/etc/freesynergy/thing.conf",
                b"x=1\n".to_vec(),
                0o644,
                true,
            )
            .unwrap(),
        ],
        links: vec![Link::new("/usr/bin/fs-thing", "fs-starter").unwrap()],
        requires: vec![
            Req {
                name: "fs-starter".into(),
                at_least: Some("0.0.14".into()),
                kind: ReqKind::Requires,
            },
            Req {
                name: "fs-extra".into(),
                at_least: None,
                kind: ReqKind::Recommends,
            },
        ],
        provides: vec![("fs-form".into(), "2".into())],
        obsoletes: vec![Obsolete {
            name: "fs-old".into(),
            below: "1.0".into(),
            kind: None,
        }],
        conflicts: vec!["fs-other".into()],
        source_date: 1_700_000_000,
        kind: PackageKind::Program,
        capability_prefixes: Vec::new(),
        extra_binaries: Vec::new(),
    }
}

fn written() -> Vec<u8> {
    bytes(&spec().checked().unwrap()).unwrap()
}

#[test]
fn the_reader_returns_what_the_writer_was_given() {
    let reading = run(&written(), Limits::default()).unwrap();
    let c = &reading.control;
    assert_eq!(
        (
            c.package.as_str(),
            c.version.as_str(),
            c.architecture.as_str()
        ),
        ("fs-thing", "1.2.3-1", "all")
    );
    assert_eq!(c.summary, "A thing");
    assert_eq!(c.description, "First line.\n\nSecond line.");
    assert_eq!(c.homepage.as_deref(), Some("https://example.org/thing"));
    let names = |list: &[fs_format_deb::Relation]| -> Vec<String> {
        list.iter()
            .map(|r| {
                let a = &r.alternatives[0];
                match &a.constraint {
                    Some(k) => format!("{} ({} {})", a.name, k.op, k.version),
                    None => a.name.clone(),
                }
            })
            .collect()
    };
    assert_eq!(names(&c.depends), ["fs-starter (>= 0.0.14)"]);
    assert_eq!(names(&c.recommends), ["fs-extra"]);
    assert_eq!(names(&c.provides), ["fs-form (= 2)"]);
    assert_eq!(names(&c.replaces), ["fs-old (<< 1.0)"]);
    assert_eq!(names(&c.breaks), ["fs-old (<< 1.0)"]);
    assert_eq!(names(&c.conflicts), ["fs-other"]);
    assert!(c.installed_size_kib.is_some());
}

#[test]
fn the_entries_md5sums_and_scripts_are_what_the_spec_holds() {
    let reading = run(&written(), Limits::default()).unwrap();
    let find = |name: &str| {
        reading
            .entries
            .iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("{name} missing"))
    };
    let file = find("usr/share/freesynergy/programs/thing/a.txt");
    assert_eq!(
        (file.kind, file.size, file.mode & 0o7777),
        (EntryKind::File, 6, 0o644)
    );
    let folder = find("usr/share/freesynergy/programs/thing");
    assert_eq!(
        (folder.kind, folder.mode & 0o7777),
        (EntryKind::Directory, 0o750)
    );
    let link = find("usr/bin/fs-thing");
    assert_eq!(
        (link.kind, link.link_target.as_deref()),
        (EntryKind::Symlink, Some("fs-starter"))
    );
    assert!(
        reading
            .entries
            .iter()
            .all(|e| !e.name.starts_with("./") && !e.name.ends_with('/'))
    );
    let sum = reading
        .md5sums
        .iter()
        .find(|m| m.path == "usr/share/freesynergy/programs/thing/a.txt")
        .unwrap();
    assert_eq!(sum.md5.as_slice(), Md5::digest(b"hello\n").as_slice());
    assert_eq!(reading.control_files, ["conffiles"]);
}

#[test]
fn every_compression_reads_the_same_data() {
    let data = files(&[("./usr/bin/x", b"abc"), ("./usr/share/y", b"defgh")]);
    let want = run(&deb(gzip, ".gz", &data), Limits::default()).unwrap();
    assert_eq!(want.entries.len(), 2);
    for (pack, suffix) in [
        (plain as fn(&[u8]) -> Vec<u8>, ""),
        (xz, ".xz"),
        (zstd, ".zst"),
    ] {
        assert_eq!(
            run(&deb(pack, suffix, &data), Limits::default()).unwrap(),
            want,
            "{suffix:?}"
        );
    }
}

#[test]
fn modes_are_given_as_the_archive_says_them() {
    let mut h = tar::Header::new_gnu();
    h.set_size(1);
    h.set_mode(0o4755);
    h.set_cksum();
    let mut b = tar::Builder::new(Vec::new());
    b.append_data(&mut h, "./usr/bin/su", &b"x"[..]).unwrap();
    let reading = run(
        &deb(gzip, ".gz", &b.into_inner().unwrap()),
        Limits::default(),
    )
    .unwrap();
    assert_eq!(reading.entries[0].mode, 0o4755);
}
