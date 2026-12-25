//! Pattern: none (test). Compressed bytes left after the first gzip member, xz stream or zstd frame of the control or the data archive
//! are refused (dpkg reads them all); so is data after the end marker of a tar, and a tar without an end marker.

mod common;

use common::{CONTROL, ar, control_tar, files, gzip, refused, run, xz, zstd};
use fs_format_deb::{Limits, Refusal};

type Pack = fn(&[u8]) -> Vec<u8>;

const PACKS: [(&str, Pack); 3] = [(".gz", gzip), (".xz", xz), (".zst", zstd)];

/// A package whose control and data members are the given bytes, with the suffix of the compression.
fn package(suffix: &str, control: &[u8], data: &[u8]) -> Vec<u8> {
    ar(&[
        ("debian-binary", b"2.0\n"),
        (&format!("control.tar{suffix}"), control),
        (&format!("data.tar{suffix}"), data),
    ])
}

fn good(pack: Pack) -> (Vec<u8>, Vec<u8>) {
    (
        pack(&control_tar(CONTROL, None)),
        pack(&files(&[("./usr/bin/x", b"abc")])),
    )
}

/// The same member followed by a second valid one that holds more entries.
fn doubled(pack: Pack, first: &[u8]) -> Vec<u8> {
    let more = pack(&files(&[("./usr/bin/hidden", b"x")]));
    [first, &more[..]].concat()
}

#[test]
fn a_normal_package_of_every_compression_still_reads() {
    for (suffix, pack) in PACKS {
        let (control, data) = good(pack);
        let reading = run(&package(suffix, &control, &data), Limits::default()).expect(suffix);
        assert_eq!(reading.entries.len(), 1, "{suffix}");
    }
}

#[test]
fn a_second_member_stream_or_frame_after_the_data_archive_is_refused() {
    for (suffix, pack) in PACKS {
        let (control, data) = good(pack);
        let bytes = package(suffix, &control, &doubled(pack, &data));
        assert_eq!(
            refused(&bytes, Limits::default()),
            Refusal::TrailingData,
            "data {suffix}"
        );
    }
}

#[test]
fn a_second_member_stream_or_frame_after_the_control_archive_is_refused() {
    for (suffix, pack) in PACKS {
        let (control, data) = good(pack);
        let bytes = package(suffix, &doubled(pack, &control), &data);
        assert_eq!(
            refused(&bytes, Limits::default()),
            Refusal::TrailingData,
            "control {suffix}"
        );
    }
}

#[test]
fn one_garbage_byte_after_a_member_is_refused() {
    for (suffix, pack) in PACKS {
        let (control, data) = good(pack);
        for garbage in [0u8, 0x41] {
            let mut more = data.clone();
            more.push(garbage);
            assert_eq!(
                refused(&package(suffix, &control, &more), Limits::default()),
                Refusal::TrailingData,
                "data {suffix} {garbage}"
            );
            let mut more = control.clone();
            more.push(garbage);
            assert_eq!(
                refused(&package(suffix, &more, &data), Limits::default()),
                Refusal::TrailingData,
                "control {suffix} {garbage}"
            );
        }
    }
}

#[test]
fn a_member_that_is_not_compressed_has_no_bytes_beyond_its_tar() {
    let control = control_tar(CONTROL, None);
    let data = files(&[("./a", b"1")]);
    assert!(run(&package("", &control, &data), Limits::default()).is_ok());
    let mut more = data.clone();
    more.push(7);
    assert!(run(&package("", &control, &more), Limits::default()).is_err());
}

#[test]
fn a_non_zero_byte_after_the_end_marker_of_a_tar_is_refused_in_both_archives() {
    let control = control_tar(CONTROL, None);
    let data = files(&[("./a", b"1")]);
    let mut more_data = data.clone();
    more_data.extend([0u8; 600]);
    assert!(run(&package("", &control, &more_data), Limits::default()).is_ok());
    more_data.push(1);
    assert!(matches!(
        refused(&package("", &control, &more_data), Limits::default()),
        Refusal::BadTar(_)
    ));
    let mut more_control = control.clone();
    more_control.extend([0u8; 3]);
    more_control.push(9);
    assert!(matches!(
        refused(&package("", &more_control, &data), Limits::default()),
        Refusal::BadTar(_)
    ));
}

#[test]
fn a_tar_that_ends_at_a_block_edge_without_an_end_marker_is_refused() {
    let control = control_tar(CONTROL, None);
    let data = files(&[("./a", b"1")]);
    let cut = |raw: &[u8]| raw[..raw.len() - 1024].to_vec();
    assert!(matches!(
        refused(&package("", &control, &cut(&data)), Limits::default()),
        Refusal::BadTar(_)
    ));
    assert!(matches!(
        refused(&package("", &cut(&control), &data), Limits::default()),
        Refusal::BadTar(_)
    ));
}
