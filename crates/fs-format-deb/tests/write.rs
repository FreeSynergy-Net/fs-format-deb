//! Pattern: none (test). The spec becomes a `.deb` (ar of `debian-binary`, `control.tar.gz`, `data.tar.gz`): read back here with the
//! readers of the crates (no `dpkg` needed), and the relations of the spec (`Requires`, `Obsoletes`, `Provides`, `Conflicts`, config
//! files, links) are in the control file.

mod common;

use fs_format_deb::{bytes, file_name};
use fs_lib_package_spec::{Link, Obsolete, PackageSpec, Req, ReqKind, SpecFile};
use std::collections::BTreeMap;
use std::io::Read;

/// The bytes of a description: checked first (only a `CheckedSpec` reaches the writer), a refusal of the check is a text too.
fn made(spec: &PackageSpec) -> Result<Vec<u8>, String> {
    bytes(&spec.clone().checked().map_err(|e| e.to_string())?)
}

/// The file name of a description, checked first.
fn named(spec: &PackageSpec) -> Result<String, String> {
    file_name(&spec.clone().checked().map_err(|e| e.to_string())?)
}

/// The members of a `.deb`: name -> bytes, in file order.
fn members(deb: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut ar = ar::Archive::new(deb);
    let mut v = Vec::new();
    while let Some(e) = ar.next_entry() {
        let mut e = e.unwrap();
        let name = String::from_utf8(e.header().identifier().to_vec()).unwrap();
        let mut b = Vec::new();
        e.read_to_end(&mut b).unwrap();
        v.push((name, b));
    }
    v
}

/// The entries of a `.tar.gz`: path (without a leading `./`) -> (kind, mode, bytes or link target).
fn unpack(gz: &[u8]) -> BTreeMap<String, (tar::EntryType, u32, Vec<u8>)> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(gz));
    let mut found = BTreeMap::new();
    for entry in archive.entries().unwrap() {
        let mut entry = entry.unwrap();
        let path = entry
            .path()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches("./")
            .to_string();
        let kind = entry.header().entry_type();
        let mode = entry.header().mode().unwrap();
        let mut body = Vec::new();
        if kind.is_symlink() {
            body = entry
                .link_name()
                .unwrap()
                .unwrap()
                .to_string_lossy()
                .as_bytes()
                .to_vec();
        } else {
            entry.read_to_end(&mut body).unwrap();
        }
        found.insert(path, (kind, mode, body));
    }
    found
}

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
        kind: fs_lib_package_spec::PackageKind::Program,
        capability_prefixes: Vec::new(),
        extra_binaries: Vec::new(),
    }
}

#[test]
fn the_spec_becomes_an_ar_of_three_members_in_the_order_dpkg_needs() {
    let deb = made(&spec()).unwrap();
    assert!(deb.starts_with(b"!<arch>\n"));
    let m = members(&deb);
    let names: Vec<&str> = m.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["debian-binary", "control.tar.gz", "data.tar.gz"]);
    assert_eq!(m[0].1, b"2.0\n");
}

#[test]
fn the_control_file_carries_every_relation_of_the_spec() {
    let m = members(&made(&spec()).unwrap());
    let ctl = unpack(&m[1].1);
    let text = String::from_utf8(ctl["control"].2.clone()).unwrap();
    for line in [
        "Package: fs-thing",
        "Version: 1.2.3-1",
        "Architecture: all",
        "Depends: fs-starter (>= 0.0.14)",
        "Recommends: fs-extra",
        "Provides: fs-form (= 2)",
        "Replaces: fs-old (<< 1.0)",
        "Breaks: fs-old (<< 1.0)",
        "Conflicts: fs-other",
        "Homepage: https://example.org/thing",
        "Description: A thing",
        " First line.",
        " .",
        " Second line.",
    ] {
        assert!(
            text.lines().any(|l| l == line),
            "missing {line:?} in\n{text}"
        );
    }
    assert_eq!(
        String::from_utf8(ctl["conffiles"].2.clone()).unwrap(),
        "/etc/freesynergy/thing.conf\n"
    );
    assert!(text.contains("Installed-Size: 1\n"), "{text}");
}

#[test]
fn the_data_has_files_folders_links_and_matching_md5sums() {
    let m = members(&made(&spec()).unwrap());
    let d = unpack(&m[2].1);
    assert_eq!(
        d["usr/share/freesynergy/programs/thing/a.txt"].2,
        b"hello\n"
    );
    assert_eq!(
        d["usr/share/freesynergy/programs/thing/"].1, 0o750,
        "an own folder keeps its mode"
    );
    assert_eq!(d["usr/"].1, 0o755, "a folder above is made with 0755");
    let l = &d["usr/bin/fs-thing"];
    assert!(l.0.is_symlink());
    assert_eq!(l.2, b"fs-starter");
    let sums = String::from_utf8(unpack(&m[1].1)["md5sums"].2.clone()).unwrap();
    assert!(
        sums.contains(
            "b1946ac92492d2347c6235b4d2611184  usr/share/freesynergy/programs/thing/a.txt\n"
        ),
        "{sums}"
    );
    assert!(sums.contains("etc/freesynergy/thing.conf"), "{sums}");
}

#[test]
fn the_same_spec_and_source_date_give_the_same_bytes() {
    assert_eq!(made(&spec()).unwrap(), made(&spec()).unwrap());
}

#[test]
fn the_cpu_names_and_the_file_name_follow_debian() {
    let mut s = spec();
    for (rpm, deb) in [("noarch", "all"), ("x86_64", "amd64"), ("aarch64", "arm64")] {
        s.arch = rpm.into();
        assert_eq!(named(&s).unwrap(), format!("fs-thing_1.2.3-1_{deb}.deb"));
    }
    s.arch = "riscv64".into();
    assert!(named(&s).is_err());
}

#[test]
fn a_value_that_would_break_the_control_file_is_refused() {
    let mut s = spec();
    s.name = "fs-thing\nEvil: yes".into();
    assert!(made(&s).is_err());
    let mut s = spec();
    s.version = "1 2".into();
    assert!(made(&s).is_err());
}

#[test]
fn the_same_spec_in_another_order_gives_the_same_bytes() {
    let mut other = spec();
    other.files.reverse();
    other.requires.reverse();
    assert_eq!(made(&spec()).unwrap(), made(&other).unwrap());
}

#[test]
fn another_source_date_gives_other_bytes() {
    let mut later = spec();
    later.source_date += 1;
    assert_ne!(made(&spec()).unwrap(), made(&later).unwrap());
}

#[test]
fn a_description_that_fails_its_own_check_writes_nothing() {
    let mut bad = spec();
    bad.links = vec![Link::new("/usr/bin/fs-evil", "sh").unwrap()];
    assert!(made(&bad).is_err());
}

#[test]
fn a_control_character_in_the_description_or_the_summary_is_refused() {
    for bad in ["one\rtwo", "one\u{1b}[31mred", "one\u{0}two"] {
        let mut s = spec();
        s.description = bad.into();
        assert!(made(&s).is_err(), "{bad:?}");
        let mut s = spec();
        s.summary = bad.into();
        assert!(made(&s).is_err(), "{bad:?}");
    }
    // a line break and a tab are text, not control
    let mut s = spec();
    s.description = "one\n\ttwo".into();
    assert!(made(&s).is_ok());
}

#[test]
fn the_program_file_is_written_untouched() {
    let m = members(&made(&spec()).unwrap());
    let d = unpack(&m[2].1);
    assert_eq!(
        d["usr/share/freesynergy/programs/thing/program.toml"].2,
        common::program_text("fs-thing", "1.2.3").as_bytes()
    );
}
