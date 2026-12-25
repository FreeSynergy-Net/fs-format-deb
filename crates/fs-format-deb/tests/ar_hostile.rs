//! Pattern: none (test). Hostile `ar` containers: truncation, size fields, member count, order, names.

mod common;

use common::{ar, deb_gz, files, refused, run};
use fs_format_deb::{Bound, Limits, Refusal};

fn good() -> Vec<u8> {
    deb_gz(&files(&[("./usr/a", b"x")]))
}

#[test]
fn a_good_package_reads() {
    assert!(run(&good(), Limits::default()).is_ok());
}

#[test]
fn a_truncated_ar_is_refused_at_every_length_without_a_panic() {
    let bytes = good();
    let whole = run(&bytes, Limits::default()).unwrap();
    for cut in 0..bytes.len() {
        // only the missing padding byte of the last member is no harm: the whole reading is the same
        if let Ok(reading) = run(&bytes[..cut], Limits::default()) {
            assert!(cut + 1 == bytes.len() && reading == whole, "cut at {cut}");
        }
    }
}

#[test]
fn no_magic_is_refused() {
    assert!(matches!(
        refused(b"not an ar archive at all", Limits::default()),
        Refusal::BadArchive(_)
    ));
}

#[test]
fn a_size_field_past_the_end_is_refused() {
    let mut bytes = good();
    // the size field of the first member: 10 bytes at offset 8 + 48
    bytes[56..66].copy_from_slice(b"9999999   ");
    assert!(
        matches!(refused(&bytes, Limits::default()), Refusal::BadArchive(why) if why.contains("past the end"))
    );
}

#[test]
fn a_size_field_over_the_member_bound_is_refused_before_it_is_used() {
    let mut bytes = good();
    bytes[56..66].copy_from_slice(b"9999999999");
    assert_eq!(
        refused(&bytes, Limits::default()),
        Refusal::TooLarge(Bound::ArMember)
    );
}

#[test]
fn non_digit_and_space_garbage_size_fields_are_refused() {
    for field in [
        &b"          "[..],
        b"4x        ",
        b"-4        ",
        b" 4        ",
        b"0x4       ",
        b"4 4       ",
        b"+4        ",
        b"4\0        ",
    ] {
        let mut bytes = good();
        bytes[56..66].copy_from_slice(field);
        assert!(
            matches!(refused(&bytes, Limits::default()), Refusal::BadArchive(_)),
            "{field:?}"
        );
    }
}

#[test]
fn a_bad_header_end_is_refused() {
    let mut bytes = good();
    bytes[66..68].copy_from_slice(b"XX");
    assert!(matches!(
        refused(&bytes, Limits::default()),
        Refusal::BadArchive(_)
    ));
}

#[test]
fn an_unknown_compression_is_refused_by_name() {
    let bytes = ar(&[
        ("debian-binary", b"2.0\n"),
        ("control.tar.bz2", b"x"),
        ("data.tar.bz2", b"x"),
    ]);
    assert_eq!(
        refused(&bytes, Limits::default()),
        Refusal::Unsupported(".bz2".into())
    );
}
