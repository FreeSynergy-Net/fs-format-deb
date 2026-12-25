//! Pattern: none (test). Hostile control data: missing fields, bad stanzas, the size bound, bad `md5sums` lines.

mod common;

use common::{CONTROL, ar, files, gzip, refused, run, with_control};
use fs_format_deb::{Bound, Limits, Refusal};

#[test]
fn a_control_file_without_package_version_or_architecture_is_refused() {
    for text in [
        "Version: 1\nArchitecture: all\n",
        "Package: a\nArchitecture: all\n",
        "Package: a\nVersion: 1\n",
        "",
        "Package: a b\nVersion: 1\nArchitecture: all\n",
    ] {
        assert!(
            matches!(
                refused(&with_control(text, None), Limits::default()),
                Refusal::BadControl(_)
            ),
            "{text:?}"
        );
    }
}

#[test]
fn a_bad_control_file_is_refused() {
    for text in [
        "Package: a\nVersion: 1\nArchitecture: all\nPackage: b\n",
        "Package: a\nVersion: 1\nArchitecture: all\n\nPackage: b\nVersion: 2\nArchitecture: all\n",
        "no colon here\n",
        "Package: a\nVersion: 1\nArchitecture: all\nDepends: a (>> \n",
        "Package: a\nVersion: 1\nArchitecture: all\nDepends: a,,b\n",
        "Package: a\u{0}\nVersion: 1\nArchitecture: all\n",
        "Package: a\nVersion: 1\nArchitecture: all\nInstalled-Size: big\n",
        " continuation first\nPackage: a\n",
    ] {
        assert!(
            matches!(
                refused(&with_control(text, None), Limits::default()),
                Refusal::BadControl(_)
            ),
            "{text:?}"
        );
    }
}

#[test]
fn a_control_file_over_the_bound_is_refused_without_being_read() {
    let big = format!("{CONTROL}Description: {}\n", "x".repeat(2000));
    let limits = Limits {
        max_control: 1000,
        ..Limits::default()
    };
    assert_eq!(
        refused(&with_control(&big, None), limits),
        Refusal::TooLarge(Bound::Control)
    );
}

#[test]
fn a_control_archive_without_control_or_with_two_is_refused() {
    let data = gzip(&files(&[]));
    for raw in [
        files(&[("./postinst", b"#!/bin/sh\n")]),
        files(&[
            ("./control", CONTROL.as_bytes()),
            ("control", CONTROL.as_bytes()),
        ]),
    ] {
        let bytes = ar(&[
            ("debian-binary", b"2.0\n"),
            ("control.tar.gz", &gzip(&raw)),
            ("data.tar.gz", &data),
        ]);
        assert!(run(&bytes, Limits::default()).is_err());
    }
}

#[test]
fn a_bad_md5sums_line_is_refused() {
    let good = "d41d8cd98f00b204e9800998ecf8427e  usr/bin/x\n";
    assert!(run(&with_control(CONTROL, Some(good)), Limits::default()).is_ok());
    for sums in [
        "d41d8cd98f00b204e9800998ecf8427  usr/bin/x\n",
        "d41d8cd98f00b204e9800998ecf8427g  usr/bin/x\n",
        "d41d8cd98f00b204e9800998ecf8427e usr/bin/x\n",
        "d41d8cd98f00b204e9800998ecf8427e  /etc/passwd\n",
        "d41d8cd98f00b204e9800998ecf8427e  ../x\n",
        "d41d8cd98f00b204e9800998ecf8427e  a\u{0}b\n",
        "garbage\n",
        "d41d8cd98f00b204e9800998ecf8427e  a\nd41d8cd98f00b204e9800998ecf8427e  a\n",
    ] {
        assert!(
            run(&with_control(CONTROL, Some(sums)), Limits::default()).is_err(),
            "{sums:?}"
        );
    }
}
