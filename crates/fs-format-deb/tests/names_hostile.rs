//! Pattern: none (test). Hostile names: absolute, `..`, NUL, control and format characters, the length bound, duplicates.

mod common;

use common::{deb_gz, long_named, refused, run, tar, with_data};
use fs_format_deb::{Bound, Limits, Refusal};
use tar::EntryType::Directory;

#[test]
fn absolute_and_dotdot_names_are_refused() {
    for name in ["/etc/passwd", "./usr/../../etc/x", "../x", "a/../../b", "/"] {
        let bytes = deb_gz(&long_named(name.as_bytes()));
        assert_eq!(
            refused(&bytes, Limits::default()),
            Refusal::LeavesDirectory,
            "{name}"
        );
    }
}

#[test]
fn nul_control_and_format_characters_in_a_name_are_refused() {
    for name in [
        "a\0b",
        "a\nb",
        "a\u{1b}[0m",
        "a\u{202e}b",
        "a\u{200b}b",
        "a\u{feff}b",
    ] {
        let bytes = deb_gz(&long_named(name.as_bytes()));
        assert_eq!(
            refused(&bytes, Limits::default()),
            Refusal::BadName,
            "{name:?}"
        );
    }
    assert_eq!(
        refused(&deb_gz(&long_named(&[0xff, 0xfe])), Limits::default()),
        Refusal::BadName
    );
}

#[test]
fn a_name_of_the_longest_length_passes_and_one_more_is_refused() {
    let limits = Limits {
        max_name_len: 200,
        ..Limits::default()
    };
    let ok = format!("./{}", "a".repeat(198));
    assert!(run(&deb_gz(&long_named(ok.as_bytes())), limits).is_ok());
    let bad = format!("./{}", "a".repeat(199));
    assert_eq!(
        refused(&deb_gz(&long_named(bad.as_bytes())), limits),
        Refusal::TooLarge(Bound::NameLen)
    );
}

#[test]
fn duplicate_entries_and_a_path_below_a_file_are_refused() {
    for items in [
        vec![("./a", &b"1"[..]), ("./a", b"2")],
        vec![("./a", b"1"), ("a", b"2")],
        vec![("./a", b"1"), ("./a/b", b"2")],
    ] {
        assert_eq!(
            refused(&with_data(&items), Limits::default()),
            Refusal::Duplicate
        );
    }
    let twice = tar(&[("./d/", Directory, b"", ""), ("./d/", Directory, b"", "")]);
    assert_eq!(
        refused(&deb_gz(&twice), Limits::default()),
        Refusal::Duplicate
    );
}
