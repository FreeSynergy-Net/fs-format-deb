//! Pattern: none (test). Link targets: a HARD link names an earlier non-folder entry through the same name rules; a symbolic link target is
//! not judged here. A file or link may not take the path of a folder part that earlier entries lie below, and the other way round.

mod common;

use common::{deb_gz, refused, run, tar};
use fs_format_deb::{EntryKind, Limits, Refusal};
use tar::EntryType::{Directory, Link, Regular, Symlink};

type Item<'a> = (&'a str, tar::EntryType, &'a [u8], &'a str);

fn pack(items: &[Item<'_>]) -> Vec<u8> {
    deb_gz(&tar(items))
}

#[test]
fn a_hard_link_to_an_earlier_file_is_accepted() {
    let bytes = pack(&[
        ("./usr/bin/a", Regular, b"x", ""),
        ("./usr/bin/b", Link, b"", "./usr/bin/a"),
    ]);
    let reading = run(&bytes, Limits::default()).unwrap();
    assert_eq!(reading.entries[1].kind, EntryKind::Hardlink);
}

#[test]
fn a_hard_link_with_a_bad_target_is_refused() {
    for target in ["/etc/shadow", "../x", "usr/../../x"] {
        let bytes = pack(&[("./b", Link, b"", target)]);
        assert_eq!(
            refused(&bytes, Limits::default()),
            Refusal::LeavesDirectory,
            "{target}"
        );
    }
    // a target that is not yet seen, that is missing, that is a folder, that is the root
    for items in [
        vec![
            ("./b", Link, &b""[..], "./later"),
            ("./later", Regular, b"x", ""),
        ],
        vec![("./b", Link, b"", "./nothing")],
        vec![("./d", Directory, b"", ""), ("./b", Link, b"", "./d")],
        vec![("./b", Link, b"", "./")],
    ] {
        assert!(
            matches!(
                refused(&pack(&items), Limits::default()),
                Refusal::BadTar(_)
            ),
            "{items:?}"
        );
    }
}

#[test]
fn the_target_of_a_symbolic_link_is_not_judged_by_the_reader() {
    let bytes = pack(&[
        ("./a", Symlink, b"", "/etc/shadow"),
        ("./b", Symlink, b"", "../../x"),
    ]);
    let reading = run(&bytes, Limits::default()).unwrap();
    assert_eq!(
        reading.entries[0].link_target.as_deref(),
        Some("/etc/shadow")
    );
}

#[test]
fn an_entry_below_an_earlier_file_or_symlink_is_refused() {
    for kind in [Regular, Symlink] {
        let link = if kind == Symlink { "t" } else { "" };
        let bytes = pack(&[("./a", kind, b"", link), ("./a/b", Regular, b"", "")]);
        assert_eq!(refused(&bytes, Limits::default()), Refusal::Duplicate);
    }
}

#[test]
fn a_file_or_symlink_over_an_earlier_path_with_entries_below_it_is_refused() {
    for kind in [Regular, Symlink] {
        let link = if kind == Symlink { "t" } else { "" };
        let bytes = pack(&[("./a/b", Regular, b"", ""), ("./a", kind, b"", link)]);
        assert_eq!(refused(&bytes, Limits::default()), Refusal::Duplicate);
    }
    // a folder entry that comes after its children is fine
    let bytes = pack(&[("./a/b", Regular, b"", ""), ("./a", Directory, b"", "")]);
    assert!(run(&bytes, Limits::default()).is_ok());
}
