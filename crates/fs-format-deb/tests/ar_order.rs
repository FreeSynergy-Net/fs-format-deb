//! Pattern: none (test). Hostile `ar` members: count, order, doubled and foreign members, the version member, trailing bytes.

mod common;

use common::{CONTROL, ar, control_tar, files, gzip, members, refused};
use fs_format_deb::{Bound, Limits, Refusal};

#[test]
fn more_members_than_the_bound_are_refused() {
    let tar = gzip(&control_tar(CONTROL, None));
    let data = gzip(&files(&[]));
    let four = ar(&[
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", &tar),
        ("data.tar.gz", &data),
        ("data.tar.gz", &data),
    ]);
    assert_eq!(
        refused(&four, Limits::default()),
        Refusal::TooLarge(Bound::Members)
    );
    // with the bound raised, the second data member is refused for what it is
    let raised = Limits {
        max_members: 4,
        ..Limits::default()
    };
    assert!(matches!(refused(&four, raised), Refusal::BadMembers(_)));
}

#[test]
fn members_out_of_order_or_doubled_or_foreign_are_refused() {
    let control = gzip(&control_tar(CONTROL, None));
    let data = gzip(&files(&[]));
    let cases = [
        ar(&[
            ("control.tar.gz", &control),
            ("debian-binary", b"2.0\n"),
            ("data.tar.gz", &data),
        ]),
        ar(&[
            ("debian-binary", b"2.0\n"),
            ("data.tar.gz", &data),
            ("control.tar.gz", &control),
        ]),
        ar(&[
            ("debian-binary", b"2.0\n"),
            ("control.tar.gz", &control),
            ("control.tar.gz", &control),
        ]),
        ar(&[
            ("debian-binary", b"2.0\n"),
            ("control.tar.gz", &control),
            ("evil", &data),
        ]),
        ar(&[("debian-binary", b"2.0\n"), ("control.tar.gz", &control)]),
        ar(&[
            ("_gpgorigin", b"x"),
            ("debian-binary", b"2.0\n"),
            ("control.tar.gz", &control),
        ]),
    ];
    for case in cases {
        assert!(matches!(
            refused(&case, Limits::default()),
            Refusal::BadMembers(_)
        ));
    }
}

#[test]
fn the_version_member_must_say_two() {
    let control = gzip(&control_tar(CONTROL, None));
    let data = gzip(&files(&[]));
    for text in [
        &b"1.0\n"[..],
        b"",
        b"3.0\n",
        b"2.0\nand a very long line that is no version",
    ] {
        let bytes = ar(&[
            ("debian-binary", text),
            ("control.tar.gz", &control),
            ("data.tar.gz", &data),
        ]);
        assert!(
            matches!(refused(&bytes, Limits::default()), Refusal::BadMembers(_)),
            "{text:?}"
        );
    }
}

#[test]
fn trailing_bytes_that_are_no_member_are_refused() {
    let mut bytes = members(&gzip(&control_tar(CONTROL, None)), &gzip(&files(&[])));
    bytes.extend(b"junk");
    let raised = Limits {
        max_members: 4,
        ..Limits::default()
    };
    assert!(matches!(refused(&bytes, raised), Refusal::BadArchive(_)));
}
